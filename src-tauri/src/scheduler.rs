use super::*;
use std::cell::RefCell;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

#[test]
fn every_ipc_command_has_an_explicit_scheduling_policy() -> AppResult<()> {
    let (_temp, engine) = crate::tests::sandbox()?;
    let state = Runtime::shared(engine);
    let source = include_str!("lib.rs");
    let registered: HashSet<_> = source
        .split_once("generate_handler![")
        .unwrap()
        .1
        .split(']')
        .next()
        .unwrap()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let commands: HashSet<_> = source
        .split_once("commands! {")
        .unwrap()
        .1
        .split('}')
        .next()
        .unwrap()
        .lines()
        .filter_map(|line| line.split_once('(').map(|(name, _)| name.trim()))
        .collect();
    assert_eq!(registered, commands);
    assert_eq!(commands.len(), 131);
    for name in commands {
        let read_only = matches!(
            name,
            "list_suite_preview_assets"
                | "read_preview_images"
                | "get_exclusive_comparison"
                | "list_all_hotkeys"
                | "list_exclusive_groups"
                | "suggest_exclusive_candidates"
                | "get_avatar_batch"
                | "get_mod_configs"
                | "get_health"
                | "get_overview"
                | "detect_game_paths"
                | "list_suites"
                | "get_suite_detail"
                | "preview_disable_impact"
                | "list_all_tags"
                | "list_trash"
                | "get_dependency_graph"
                | "list_smapi_logs"
                | "parse_smapi_log"
                | "list_profiles"
                | "list_saves"
                | "list_save_backups"
                | "get_update_queue"
                | "list_pairings"
                | "export_pairings"
                | "list_staging"
                | "list_vault_snapshots"
                | "get_i18n_diff"
                | "list_jobs"
                | "get_settings"
                | "list_npcs"
                | "get_npc_detail"
                | "get_last_game_exit"
                | "bisect_preview"
                | "bisect_status"
                | "bisect_report"
                | "get_npc_look_status"
                | "get_npc_look_summary"
                | "get_npc_look_candidates"
                | "get_localization_overview"
                | "get_app_update_status"
                | "get_save_guard_status"
                | "inspect_save_mods"
                | "list_boot_runs"
                | "get_boot_run_detail"
                | "preview_boot_optimizations"
        );
        // These local operations only read Mods and serialize other effects under the engine lock.
        let local = matches!(
            name,
            "save_suite_note"
                | "save_exclusive_group"
                | "delete_exclusive_group"
                | "set_suite_avatar"
                | "set_suite_tags"
                | "purge_trash"
                | "open_path_in_explorer"
                | "create_profile"
                | "update_profile"
                | "delete_profile"
                | "backup_save"
                | "restore_save_backup"
                | "launch_game"
                | "register_nxm_protocol"
                | "unregister_nxm_protocol"
                | "mark_queue_download_waiting"
                | "set_npc_look_choice"
                | "reset_npc_look_choices"
                | "apply_npc_look_set_to_all"
                | "resolve_save_profile_mismatch"
                | "cancel_app_update_download"
                | "skip_app_update_version"
                | "restart_app"
                | "sync_save_guard"
        );
        let tracked = Running::start(&state, name.into())?.is_some();
        assert_ne!(
            network_job(name) || changes_mods(name) || tracked,
            read_only || local,
            "{name}"
        );
    }
    Ok(())
}

pub(super) type AppState = Arc<Runtime>;
pub(super) struct Runtime {
    engine: Arc<AsyncMutex<Engine>>,
    active: Mutex<HashSet<String>>,
}

impl Runtime {
    pub(super) fn shared(engine: Engine) -> AppState {
        let state = Arc::new(Self {
            engine: Arc::new(AsyncMutex::new(engine)),
            active: Mutex::default(),
        });
        if let Ok(mut guard) = state.engine.try_lock() {
            guard.runtime = Some(Arc::downgrade(&state));
        }
        state
    }
}

// 连接、配置和只读扫描快照归本次任务所有。共享引擎只在准备和提交阶段上锁。
pub(super) struct Session {
    state: AppState,
    guard: RefCell<Option<OwnedMutexGuard<Engine>>>,
}
impl Engine {
    fn session(state: AppState, guard: OwnedMutexGuard<Engine>) -> AppResult<Self> {
        let db = db::Db(rusqlite::Connection::open_with_flags(
            guard.root.join("manager.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?);
        db.0.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA synchronous=FULL;")?;
        Ok(Self {
            runtime: guard.runtime.clone(),
            #[cfg(test)]
            events: guard.events.clone(),
            #[cfg(test)]
            full_events: guard.full_events.clone(),
            game_running: guard.game_running,
            exe_path: guard.exe_path.clone(),
            app_update_ctl: guard.app_update_ctl.clone(),
            root: guard.root.clone(),
            db,
            cfg: guard.cfg.clone(),
            logs: guard.logs.clone(),
            http: guard.http.clone(),
            downloads: guard.downloads.clone(),
            images: guard.images.clone(),
            app: guard.app.clone(),
            library: guard.library.clone(),
            local_glossary: guard.local_glossary.clone(),
            npc_cache: guard.npc_cache.clone(),
            last_good_looks: guard.last_good_looks.clone(),
            last_good_choices: guard.last_good_choices.clone(),
            last_npc_look_cleaned: guard.last_npc_look_cleaned.clone(),
            npc_look_memo: guard.npc_look_memo.clone(),
            save_content_fp: guard.save_content_fp.clone(),
            save_guard_fp: guard.save_guard_fp.clone(),
            save_guard_index: guard.save_guard_index.clone(),
            save_guard_dirty: guard.save_guard_dirty.clone(),
            session: Some(Session {
                state,
                guard: RefCell::new(Some(guard)),
            }),
        })
    }
    // 批量、组合与 nxm 三个入口在释放锁之前按文件占位，失败退出时自动释放。
    pub(super) fn reserve_nexus(&self, n: &str, f: i64) -> AppResult<Option<Running>> {
        let Some(session) = &self.session else {
            return Ok(None);
        };
        Running::start(&session.state, format!("nexus:{n}:{f}"))
    }
    pub(super) fn network<T>(&self, future: impl std::future::Future<Output = T>) -> T {
        let Some(session) = &self.session else {
            return block(future);
        };
        drop(session.guard.take());
        let value = block(future);
        session
            .guard
            .replace(Some(session.state.engine.clone().blocking_lock_owned()));
        value
    }
}

fn read_only_network(name: &str) -> bool {
    matches!(
        name,
        "discover_pairings"
            | "fetch_suite_changelog"
            | "search_nexus_mods"
            | "get_nexus_mod_bundle"
            | "get_suite_guide"
            | "resolve_missing_deps"
            | "upload_smapi_log"
    )
}
fn network_job(name: &str) -> bool {
    read_only_network(name)
        || matches!(
            name,
            "download_auto_github"
                | "download_nexus_premium"
                | "ingest_nxm_url"
                | "install_nexus_bundle"
                | "scan_mods"
                | "discover_pairings_batch"
                | "save_pairing"
                | "update_settings"
                | "sync_suite_summaries"
                | "translate_suite_summaries"
                | "translate_suite_changelog"
                | "sync_nexus_thumbnails"
                | "translate_i18n"
                | "translate_compat_summaries"
                | "install_missing_deps"
                | "apply_updates_batch"
                | "check_app_update"
                | "download_app_update"
        )
}
fn changes_mods(name: &str) -> bool {
    matches!(
        name,
        "apply_staging"
            | "rollback_job"
            | "rollback_jobs"
            | "bisect_start"
            | "bisect_answer"
            | "bisect_restore_saves"
            | "bisect_finish"
            | "install_nexus_bundle"
            | "install_missing_deps"
            | "toggle_mods"
            | "uninstall_suites"
            | "restore_trash"
            | "move_suite_category"
            | "switch_profile"
            | "create_playthrough_profile"
            | "create_category_folder"
            | "select_exclusive_option"
            | "translate_i18n"
            | "update_i18n_entry"
            | "save_mod_config"
            | "restore_mod_config_backup"
            | "adopt_i18n_wording"
            | "apply_updates_batch"
            | "ingest_nxm_url"
            | "install_npc_look_mod"
            | "disable_npc_look_mod"
            | "launch_for_save"
            | "apply_boot_optimization"
            | "revert_boot_optimization"
    )
}
fn conflicts(a: &str, b: &str) -> bool {
    // 已获取的套件、配对和词典快照不能跨越目标目录变更或另一笔冲突写入。
    let installs = matches!(
        a,
        "install_nexus_bundle" | "install_missing_deps" | "apply_updates_batch"
    );
    matches!(a, "update_settings") && (network_job(b) || changes_mods(b))
        || (installs || matches!(a, "scan_mods" | "translate_i18n")) && changes_mods(b)
        || (installs || a == "scan_mods")
            && matches!(
                b,
                "save_pairing"
                    | "delete_pairing"
                    | "import_pairings"
                    | "mark_staging_pairings_up_to_date"
            )
        || installs
            && matches!(
                b,
                "scan_mods"
                    | "remove_staging_item"
                    | "update_staging_item"
                    | "download_auto_github"
                    | "download_nexus_premium"
                    | "set_suite_defer"
            )
        || a == "save_pairing"
            && matches!(
                b,
                "import_pairings" | "delete_pairing" | "mark_staging_pairings_up_to_date"
            )
        || a == "translate_suite_summaries" && b == "save_suite_summary_zh"
        || a == "download_auto_github" && b == "set_suite_defer"
        || matches!(a, "apply_app_update" | "rollback_app_update")
            && (matches!(
                b,
                "download_app_update"
                    | "apply_app_update"
                    | "rollback_app_update"
                    | "update_settings"
            ) || changes_mods(b))
}
pub(super) struct Running {
    state: AppState,
    key: String,
}
impl Running {
    fn start(state: &AppState, key: String) -> AppResult<Option<Self>> {
        let name = key.split(':').next().unwrap_or_default();
        let track = name == "nexus"
            || network_job(name) && !read_only_network(name)
            || changes_mods(name)
            || matches!(
                name,
                "remove_staging_item"
                    | "update_staging_item"
                    | "stage_archive_paths"
                    | "scan_downloads_folder"
                    | "create_vault_snapshot"
                    | "delete_pairing"
                    | "import_pairings"
                    | "save_suite_summary_zh"
                    | "set_suite_defer"
                    | "mark_staging_pairings_up_to_date"
                    | "apply_app_update"
                    | "rollback_app_update"
            );
        if !track {
            return Ok(None);
        }
        let mut active = state.active.lock().unwrap_or_else(|e| e.into_inner());
        if active.iter().any(|k| {
            let other = k.split(':').next().unwrap_or_default();
            k == &key || conflicts(name, other) || conflicts(other, name)
        }) {
            return Err(AppError::new(
                "JOB_RUNNING",
                "同类任务或相关写入正在进行，请稍后重试",
            ));
        }
        active.insert(key.clone());
        Ok(Some(Self {
            state: state.clone(),
            key,
        }))
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        self.state
            .active
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.key);
    }
}
pub(super) async fn dispatch<T: Send + 'static>(
    state: AppState,
    key: String,
    f: impl FnOnce(&mut Engine) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    let job = Running::start(&state, key.clone())?;
    let engine = state.engine.clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let _job = job;
        let name = key.split(':').next().unwrap_or_default();
        let mut shared = state.engine.clone().blocking_lock_owned();
        if !network_job(name) {
            return f(&mut shared);
        }
        let mut task = Engine::session(state, shared)?;
        let result = f(&mut task);
        let mut shared = task
            .session
            .take()
            .and_then(|s| s.guard.into_inner())
            .ok_or_else(invalid)?;
        if name == "update_settings" && result.is_ok() {
            shared.cfg = task.cfg;
        }
        // 只合并本次命令负责的状态，不用过期的工作快照替换其他命令刚写入的缓存。
        match name {
            "scan_mods" if result.is_ok() => {
                shared.library = task.library;
                shared.local_glossary = None;
                shared.npc_cache = task.npc_cache;
                shared.npc_look_memo = task.npc_look_memo;
                shared.save_content_fp = task.save_content_fp;
                shared.save_guard_fp = task.save_guard_fp;
                shared.save_guard_index = task.save_guard_index;
                shared.last_good_looks = task.last_good_looks;
                shared.last_good_choices = task.last_good_choices;
                shared.last_npc_look_cleaned = task.last_npc_look_cleaned;
            }
            "save_pairing"
            | "translate_i18n"
            | "install_nexus_bundle"
            | "install_missing_deps"
            | "translate_compat_summaries"
            | "update_settings"
            | "translate_suite_summaries"
            | "sync_suite_summaries"
            | "sync_nexus_thumbnails"
            | "apply_updates_batch"
            | "ingest_nxm_url" => {
                shared.invalidate_library();
                if result.is_ok() {
                    shared.last_good_looks = task.last_good_looks;
                    shared.last_good_choices = task.last_good_choices;
                    shared.last_npc_look_cleaned = task.last_npc_look_cleaned;
                }
            }
            _ => {}
        }
        result
    })
    .await;
    match joined {
        Ok(result) => result,
        Err(error) => {
            engine.lock().await.invalidate_library();
            Err(AppError::new("INTERNAL_ERROR", error.to_string()))
        }
    }
}
