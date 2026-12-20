use super::*;

// 只给数据库记录附加摘要，沿用已有 IPC 结构并兼容没有摘要的旧备份。
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredSaveBackup {
    #[serde(flatten)]
    record: SaveBackupRecord,
    #[serde(default)]
    sha256: Option<String>,
}

fn append_launch_warning(result: &mut LaunchGameResult, warning: String) {
    match &mut result.warning {
        Some(previous) => {
            previous.push('。');
            previous.push_str(&warning);
        }
        None => result.warning = Some(warning),
    }
}

fn validate_save_pair(dir: &Path, name: &str) -> AppResult<()> {
    for file in ["SaveGameInfo", name] {
        if !long_path(&checked(dir, file)?)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
        {
            return Err(AppError::invalid(format!(
                "存档「{name}」的「{file}」缺失、为空或无法读取，请先检查存档"
            )));
        }
    }
    Ok(())
}

fn finish_save_restore(temp: LongTempDir, result: AppResult<SimpleOk>) -> AppResult<SimpleOk> {
    if let Err(err) = result {
        // 若第二步和逆向改名都失败，避免临时目录析构带走原档。
        if !matches!(long_path(&temp.path().join("old")).try_exists(), Ok(false)) {
            let kept = temp.keep();
            return Err(AppError::with_details(
                "IO_ERROR",
                format!(
                    "还原未完成，原存档已保留在 {}，请勿删除",
                    txt(kept.join("old"))
                ),
                json!({"reason": err}),
            ));
        }
        return Err(err);
    }
    // 存档已由 execute 还原到位，旧存档临时副本尽力清理、失败只忽略，不能让已完成的还原报错
    let _ = temp.close();
    ok()
}

#[test]
fn failed_restore_keeps_stranded_original() -> AppResult<()> {
    let root = tempfile::tempdir()?;
    let temp = LongTempDir::new_in(".sdv-mm-", root.path())?;
    let old = temp.path().join("old");
    fs::create_dir(&old)?;
    fs::write(old.join("Farm"), b"day1")?;
    let err = finish_save_restore(temp, Err(invalid())).unwrap_err();
    assert!(err.message.contains(&txt(&old)));
    assert_eq!(fs::read(old.join("Farm"))?, b"day1");
    Ok(())
}

pub type States = HashMap<String, bool>;
pub fn key(c: &ModComponent) -> String {
    format!(
        "{}|{}",
        c.unique_id,
        c.rel_path.replace("/.", "/").trim_start_matches('.')
    )
}
impl Engine {
    pub fn active(&self) -> AppResult<Option<String>> {
        Ok(self.db.get::<Option<String>>("meta", "active")?.flatten())
    }
    pub fn list_profiles(&self) -> AppResult<Vec<ModProfile>> {
        let active = self.active()?;
        let mut ps: Vec<ModProfile> = self.db.all("profiles")?;
        for p in &mut ps {
            p.is_active = Some(&p.id) == active.as_ref()
        }
        Ok(ps)
    }
    fn capture(&mut self) -> AppResult<States> {
        self.invalidate_library();
        Ok(self
            .lib()?
            .suites
            .iter()
            .flat_map(|s| &s.components)
            .map(|c| (key(c), c.enabled))
            .collect())
    }
    fn store_profile(&self, mut p: ModProfile, states: States) -> AppResult<ModProfile> {
        if p.name.trim().is_empty() {
            return Err(invalid());
        }
        if let Some(f) = &p.bound_save_folder {
            leaf(f)?;
        }
        p.enabled_count = states.values().filter(|x| **x).count() as _;
        p.disabled_count = states.len() as u64 - p.enabled_count;
        p.updated_at = now();
        p.is_active = self.active()?.as_ref() == Some(&p.id);
        self.db.transaction(|| {
            self.db.put("profiles", &p.id, &p)?;
            self.db.put("profile_states", &p.id, &states)
        })?;
        Ok(p)
    }
    pub fn create_profile(&mut self, p: CreateProfileRequest) -> AppResult<ModProfile> {
        self.create_with(p, HashMap::new())
    }
    pub fn create_with(
        &mut self,
        p: CreateProfileRequest,
        overrides: States,
    ) -> AppResult<ModProfile> {
        let mut states: States = if let Some(k) = p.clone_from_profile_id {
            self.db.need("profile_states", &k)?
        } else {
            self.capture()?
        };
        states.extend(overrides);
        let saved = self.store_profile(
            ModProfile {
                id: id(),
                name: p.name,
                description: p.description,
                color: p.color.unwrap_or_else(|| "#507A5A".into()),
                bound_save_folder: p.bound_save_folder,
                created_at: now(),
                ..Default::default()
            },
            states,
        )?;
        let _ = self.sync_save_guard_after_mutation();
        Ok(saved)
    }
    pub fn update_profile(&mut self, p: UpdateProfileRequest) -> AppResult<ModProfile> {
        let mut m: ModProfile = self.db.need("profiles", &p.profile_id)?;
        if let Some(v) = p.name {
            m.name = v
        }
        if let Some(v) = p.description {
            m.description = v
        }
        if let Some(v) = p.color {
            m.color = v
        }
        if let Some(v) = p.bound_save_folder {
            m.bound_save_folder = (!v.is_empty()).then_some(v)
        }
        let states = if p.recapture_current_state {
            self.capture()?
        } else {
            self.db.need("profile_states", &p.profile_id)?
        };
        let saved = self.store_profile(m, states)?;
        let _ = self.sync_save_guard_after_mutation();
        Ok(saved)
    }
    pub fn delete_profile(&mut self, p: ProfileIdPayload) -> AppResult<SimpleOk> {
        let res = self.db.transaction(|| {
            if self.active()?.as_ref() == Some(&p.profile_id) {
                self.db.del("meta", "active")?;
            }
            self.db.del("profile_states", &p.profile_id)?;
            self.db.del("profiles", &p.profile_id)
        })?;
        let _ = self.sync_save_guard_after_mutation();
        Ok(res)
    }
    pub fn switch_profile(&mut self, p: SwitchProfileRequest) -> AppResult<ProfileSwitchReport> {
        if !p.dry_run {
            self.guard()?
        }
        let m: ModProfile = self.db.need("profiles", &p.profile_id)?;
        let mut states: States = self.db.need("profile_states", &p.profile_id)?;
        let (active_bound_save_folder, active_bound_save_farm_name) =
            self.active_bound_save_info()?;
        self.invalidate_library();
        let suites = self.lib()?.suites.clone();
        let cs: Vec<_> = suites.iter().flat_map(|s| &s.components).collect();
        let mut r = ProfileSwitchReport {
            profile_id: m.id,
            profile_name: m.name,
            active_bound_save_folder,
            active_bound_save_farm_name,
            ..Default::default()
        };
        let mut pairs = vec![];
        let mut disabling = vec![];
        for c in &cs {
            let mut on = states.remove(&key(c));
            if on.is_none() && cs.iter().filter(|x| x.unique_id == c.unique_id).count() == 1 {
                let mut found = states
                    .keys()
                    .filter(|k| k.split_once('|').is_some_and(|v| v.0 == c.unique_id));
                if let (Some(k), None) = (found.next().cloned(), found.next()) {
                    on = states.remove(&k)
                }
            }
            if let Some(v) = on.filter(|v| *v != c.enabled) {
                if !v && c.enabled {
                    disabling.push((*c).clone());
                }
                pairs.push(ops::toggle_path(c, v)?);
                if v {
                    r.enabled_count += 1
                } else {
                    r.disabled_count += 1
                }
            } else {
                r.unchanged_count += 1
            }
        }
        r.save_content_risks = save_content::risks_for_disabling(&suites, &disabling);
        r.missing_components = states.into_keys().collect();
        r.missing_components.sort();
        r.job_id = self.perform(&pairs, p.dry_run, "switch_profile", Some(&p.profile_id))?;
        if !p.dry_run {
            self.clear_mismatch_if_resolved(&p.profile_id)?;
            r.npc_look_cleaned_choices = self.sync_npc_looks_if_installed().unwrap_or_default();
            let _ = self.sync_save_guard_after_mutation();
            self.emit(
                "profile_switched",
                r.job_id.as_deref().unwrap_or_default(),
                1,
                1,
                "预设已切换",
                Some(json!(r)),
            )
        }
        Ok(r)
    }
    pub fn list_save_backups(
        &self,
        p: OptionalSaveFolderPayload,
    ) -> AppResult<Vec<SaveBackupRecord>> {
        Ok(self
            .db
            .all::<SaveBackupRecord>("save_backups")?
            .into_iter()
            .filter(|x| p.save_folder.as_ref().is_none_or(|f| *f == x.save_folder))
            .collect())
    }
    pub(crate) fn save_path(&self, name: &str) -> AppResult<PathBuf> {
        checked(Path::new(&self.cfg.public.saves_dir), leaf(name)?)
    }
    pub fn list_saves(&self) -> AppResult<Vec<SaveGameInfo>> {
        let root = Path::new(&self.cfg.public.saves_dir);
        let mut result = vec![];
        if !root.is_dir() {
            return Ok(result);
        }
        let ps = self.list_profiles()?;
        let backups = self.list_save_backups(Default::default())?;
        for e in fs::read_dir(root)?.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let folder = txt(e.file_name());
            let Ok(path) = self.save_path(&folder) else {
                continue;
            };
            let Ok(info) = checked(&path, "SaveGameInfo") else {
                continue;
            };
            let (Ok(xml), Ok(last_played_at), Ok(files)) = (
                fs::read_to_string(&info),
                stamp(&info),
                staging::files(&path),
            ) else {
                continue;
            };
            let doc = roxmltree::Document::parse(&xml).ok();
            let field = |name: &str| {
                doc.as_ref()
                    .and_then(|d| {
                        d.root_element()
                            .children()
                            .find(|n| n.has_tag_name(name))
                            .or_else(|| d.descendants().find(|n| n.has_tag_name(name)))
                    })
                    .and_then(|n| n.text())
                    .map(String::from)
            };
            result.push(SaveGameInfo {
                folder_name: folder.clone(),
                path: txt(&path),
                farm_name: field("farmName").unwrap_or_else(|| folder.clone()),
                farmer_name: field("name").unwrap_or_default(),
                days_played: field("daysPlayed")
                    .or_else(|| field("DaysPlayed"))
                    .and_then(|x| x.parse().ok()),
                game_version: field("gameVersion"),
                size_bytes: files
                    .iter()
                    .map(|x| long_path(x).metadata().map(|m| m.len()).unwrap_or(0))
                    .sum(),
                last_played_at,
                backup_count: backups.iter().filter(|x| x.save_folder == folder).count() as _,
                bound_profile_ids: ps
                    .iter()
                    .filter(|x| x.bound_save_folder.as_ref() == Some(&folder))
                    .map(|x| x.id.clone())
                    .collect(),
                bound_profile_names: ps
                    .iter()
                    .filter(|x| x.bound_save_folder.as_ref() == Some(&folder))
                    .map(|x| x.name.clone())
                    .collect(),
            })
        }
        result.sort_by(|a, b| b.last_played_at.cmp(&a.last_played_at));
        Ok(result)
    }
    // 全量备份不能沿用展示列表的容错过滤，否则不可读的存档会静默漏备。
    pub(super) fn save_folders_on_disk(&self, require_complete: bool) -> AppResult<Vec<String>> {
        let root = Path::new(&self.cfg.public.saves_dir);
        if !root.is_absolute() || !long_path(root).is_dir() {
            return Err(AppError::not_found("找不到存档目录，请检查设置后再备份"));
        }
        let mut folders = Vec::new();
        for entry in fs::read_dir(long_path(root))? {
            let entry = entry?;
            let name = txt(entry.file_name());
            let meta = entry.path().symlink_metadata()?;
            if link(&meta) {
                return Err(AppError::invalid(format!(
                    "存档目录包含链接「{name}」，无法保证全量备份完整"
                )));
            }
            if !meta.is_dir() {
                continue;
            }
            let dir = self.save_path(&name)?;
            let info = checked(&dir, "SaveGameInfo")?;
            let main = checked(&dir, &name)?;
            if long_path(&info).try_exists()? || long_path(&main).try_exists()? {
                if require_complete {
                    validate_save_pair(&dir, &name)?;
                }
                folders.push(name);
            }
        }
        folders.sort();
        Ok(folders)
    }

    pub fn backup_save(&self, p: BackupSaveRequest) -> AppResult<SaveBackupRecord> {
        self.guard()?;
        let path = self.save_path(&p.save_folder)?;
        let backup_id = id();
        let out = checked(&self.root, &format!("save_backups/{backup_id}.zip"))?;
        let farm_name = checked(&path, "SaveGameInfo")
            .ok()
            .and_then(|f| fs::read_to_string(f).ok())
            .and_then(|xml| {
                roxmltree::Document::parse(&xml)
                    .ok()?
                    .descendants()
                    .find(|n| n.has_tag_name("farmName"))?
                    .text()
                    .map(String::from)
            })
            .unwrap_or_else(|| p.save_folder.clone());
        staging::zip_tree(&path, &out)?;
        let r = SaveBackupRecord {
            backup_id,
            save_folder: p.save_folder,
            farm_name,
            label: p.label.unwrap_or_default(),
            archive_path: txt(&out),
            size_bytes: out.metadata()?.len(),
            created_at: now(),
        };
        let stored = StoredSaveBackup {
            record: r.clone(),
            sha256: Some(app_update::sha256_file(&out)?),
        };
        self.db.put("save_backups", &r.backup_id, &stored)?;
        Ok(r)
    }
    pub fn restore_save_backup(&self, p: SaveBackupIdPayload) -> AppResult<SimpleOk> {
        self.guard()?;
        let StoredSaveBackup { record: b, sha256 } = self.db.need("save_backups", &p.backup_id)?;
        let path = self.save_path(&b.save_folder)?;
        let archive = Path::new(&b.archive_path);
        if long_path(archive).metadata()?.len() != b.size_bytes
            || matches!(sha256, Some(hash) if hash != app_update::sha256_file(archive)?)
        {
            return Err(staging::archive(
                "存档备份已被更改或损坏，已停止还原，当前存档未改动",
            ));
        }
        let temp = LongTempDir::new_in(".sdv-mm-", path.parent().ok_or_else(invalid)?)?;
        let new = temp.path().join("new");
        staging::extract_backup(archive, &new)?;
        validate_save_pair(&new, &b.save_folder)
            .map_err(|e| staging::archive(format!("备份无效，当前存档未改动。{}", e.message)))?;
        let mut moves = vec![];
        if long_path(&path).try_exists()? {
            self.backup_save(BackupSaveRequest {
                save_folder: b.save_folder,
                label: Some("还原前自动备份".into()),
            })?;
            moves.push((path.clone(), temp.path().join("old")))
        }
        moves.push((new, path));
        finish_save_restore(temp, self.execute(&moves, ok))
    }
    pub fn launch_game(&mut self, p: LaunchGameRequest) -> AppResult<LaunchGameResult> {
        self.launch_game_inner(p, None, "启动前备份", None)
    }

    /// 启动游戏核心实现（供 `launch_game` 与 `launch_for_save` 共同复用）：
    /// - 执行 F2 游戏/SMAPI 版本变化检查与基线记录；
    /// - 支持版本确认时的 `backup_all_saves` 全量备份或单存档备份；
    /// - 采用专用等待线程 + 异步通道事件驱动捕获进程退出，排空残留进程后立即推送退出判定与清零加载进度事件，
    ///   随后将 save-guard 增量同步派回主 `AppState` 的 `Engine` 串行执行（复用热缓存，不新开 `Engine::open`）。
    fn launch_game_inner(
        &mut self,
        p: LaunchGameRequest,
        override_should_backup: Option<bool>,
        backup_label: &str,
        target_save_only: Option<&str>,
    ) -> AppResult<LaunchGameResult> {
        self.guard()?;
        let game = PathBuf::from(&self.cfg.public.game_dir);
        let exe = checked(&game, "StardewModdingAPI.exe")?;
        if !exe.is_file() {
            return Err(AppError::not_found("找不到 StardewModdingAPI.exe"));
        }
        let args = shell_words::split(
            p.extra_args
                .as_deref()
                .unwrap_or(&self.cfg.public.launch_args),
        )
        .map_err(|_| invalid())?;

        // 闪退排查期间每轮都要启动游戏：开始排查时已经给所有存档备份过，不再每轮重复备份，也不重复弹版本拦截。
        let bisecting = self.db.get::<Value>("bisect", "current")?.is_some();
        let mut pending_baseline = None;
        if !bisecting {
            let (vc, new_baseline) =
                self.check_version_change_on_launch(p.acknowledge_version_change)?;
            if let Some(check) = vc {
                return Ok(LaunchGameResult {
                    launched: false,
                    version_change: Some(check),
                    ..Default::default()
                });
            }
            pending_baseline = new_baseline;
        }

        let active_profile = self.list_profiles()?.into_iter().find(|pr| pr.is_active);
        let active_profile_id = active_profile.as_ref().map(|pr| pr.id.clone());
        let active_profile_name = active_profile.as_ref().map(|pr| pr.name.clone());
        let folder = p
            .save_folder_override
            .or_else(|| active_profile.and_then(|pr| pr.bound_save_folder));
        let mut result = LaunchGameResult::default();
        let should_backup_single = override_should_backup
            .unwrap_or(p.backup_bound_save || self.cfg.public.auto_backup_save_on_launch);

        if p.backup_all_saves && !bisecting {
            let folders = self.save_folders_on_disk(true)?;
            if should_backup_single && folder.as_ref().is_some_and(|f| !folders.contains(f)) {
                return Err(AppError::not_found(
                    "全量备份未找到指定存档，请检查存档目录后重试",
                ));
            }
            for name in folders {
                let b = self.backup_save(BackupSaveRequest {
                    save_folder: name,
                    label: Some("版本更新前全量备份".into()),
                })?;
                if folder.as_deref() == Some(b.save_folder.as_str()) {
                    result.backup_created = Some(b.clone());
                }
                result.backups_created.push(b);
            }
        } else if should_backup_single && !bisecting {
            if let Some(f) = folder.clone() {
                result.backup_created = Some(self.backup_save(BackupSaveRequest {
                    save_folder: f,
                    label: Some(backup_label.into()),
                })?)
            } else {
                result.warning = Some("未绑定存档，跳过备份".into())
            }
        }

        // V1.6 R / S2：启动游戏前先取消并排空后台扫描，再增量更新 save-guard.json（从存档启动时仅同步目标存档），
        // 不与 SMAPI 抢占启动资源；同时捕获本次启动的纯 C# 兜底模组、已启用组件与模组快照供退出后方案 A 与 M5 落库。
        if let Err(err) = self.sync_save_guard_before_launch(target_save_only) {
            // 已启用助手时不能让 SMAPI 消费上一次的清单。没有助手时保留原有警告流程。
            if !matches!(
                self.find_builtin_mod(),
                Ok(None) | Ok(Some(npc_look::BuiltinInstallInfo { enabled: false, .. }))
            ) {
                return Err(AppError::with_details(
                    "IO_ERROR",
                    format!(
                        "进存档保护清单更新失败，已暂停启动，请重新检查存档后重试。{}",
                        err.message
                    ),
                    json!({"reason":err}),
                ));
            }
            append_launch_warning(
                &mut result,
                format!(
                    "进存档保护清单更新失败，游戏内提醒可能不完整。{}",
                    err.message
                ),
            );
        }
        let sg_launch_ctx = self.capture_launch_save_guard_context();
        let runtime_weak = self.runtime.clone();
        // 启动前捕获不可变模组库快照与方案上下文，供异步任务追踪启动耗时并落库 boot_runs
        let suites_snapshot = self.lib().map(|l| l.suites.clone()).unwrap_or_default();
        let fallback_versions = config::versions(&self.cfg.public.game_dir, &self.logs);
        let boot_ctx = boot_perf::BootLaunchContext::capture(
            suites_snapshot,
            active_profile_id,
            active_profile_name,
            folder,
            fallback_versions,
        );

        let app = self.app.clone();
        #[cfg(test)]
        let test_events = (self.events.clone(), self.full_events.clone());
        let log = self.logs.join("SMAPI-latest.txt");
        let (root, logs) = (self.root.clone(), self.logs.clone());
        let saves_dir = PathBuf::from(&self.cfg.public.saves_dir);
        let pre_save_mtimes = crash::snapshot_save_info_mtimes(&saves_dir);
        let initial_log_sig = boot_perf::file_signature(&log);
        let launched = std::time::SystemTime::now();
        let started = Instant::now();
        let mut child = std::process::Command::new(exe)
            .current_dir(&game)
            .args(args)
            .spawn()?;
        let pid = child.id();
        if let Some(b) = pending_baseline {
            if let Err(err) = self.save_version_baseline(&b) {
                append_launch_warning(
                    &mut result,
                    format!(
                        "已启动，但未能记录本次版本，下次可能再次提示。{}",
                        err.message
                    ),
                );
            }
        }
        result.launched = true;
        result.pid = Some(pid);

        self.emit(
            "game_status_changed",
            "",
            1,
            1,
            "SMAPI 已启动",
            Some(json!({"game_running":true,"running":true,"pid":result.pid})),
        );

        // 专用系统等待线程直接阻塞在子进程句柄上，退出瞬间 0ms 通过 oneshot 唤醒异步任务
        let (tx, mut rx) = tokio::sync::oneshot::channel::<Option<i64>>();
        std::thread::spawn(move || {
            let code = child.wait().ok().and_then(|s| s.code()).map(i64::from);
            let _ = tx.send(code);
        });

        tauri::async_runtime::spawn(async move {
            let mut following = true;
            let mut baseline_synced = false;
            let mut log_started = false;
            let mut boot_run_recorded = false;
            let mut recorded_run_id: Option<String> = None;
            let mut tracker = boot_perf::BootLiveTracker::new();
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(500));
            interval.tick().await;
            let exit_code = loop {
                tokio::select! {
                    res = &mut rx => {
                        break res.ok().flatten();
                    }
                    _ = interval.tick(), if following => {
                        let elapsed_ms = started.elapsed().as_millis() as u64;
                        if !log_started {
                            let cur_sig = boot_perf::file_signature(&log);
                            if cur_sig.is_some() && cur_sig != initial_log_sig {
                                log_started = true;
                            }
                        }
                        if log_started {
                            let changed = tracker.poll_file(&log, elapsed_ms).unwrap_or(false);
                            if !baseline_synced
                                && (tracker.game_version.is_some() || tracker.smapi_version.is_some())
                            {
                                pe_version::sync_baseline_from_smapi_log(
                                    &root,
                                    &game,
                                    tracker.game_version.as_deref(),
                                    tracker.smapi_version.as_deref(),
                                );
                                baseline_synced = true;
                            }
                            if tracker.reached_title_ready {
                                following = false;
                                if let Ok(saved) = boot_perf::finalize_and_persist_boot_run(
                                    &root,
                                    &boot_ctx,
                                    &tracker,
                                    "completed",
                                    elapsed_ms,
                                ) {
                                    recorded_run_id = Some(saved.summary.run_id);
                                    boot_run_recorded = true;
                                }
                                let title_ms = tracker.title_ready_ms.unwrap_or(elapsed_ms);
                                let secs = title_ms as f64 / 1000.0;
                                let msg = if tracker.error_count == 0 && tracker.warn_count == 0 {
                                    format!("游戏已到标题画面（用时 {secs:.1} 秒）")
                                } else {
                                    format!(
                                        "游戏已到标题画面（用时 {secs:.1} 秒，{} 个报错，{} 个警告）",
                                        tracker.error_count, tracker.warn_count
                                    )
                                };
                                let payload = Some(json!({
                                    "mods": tracker.loaded_mods,
                                    "packs": tracker.loaded_packs,
                                    "errors": tracker.error_count,
                                    "warnings": tracker.warn_count,
                                    "load_ms": title_ms,
                                    "phase": "ready",
                                    "sub_phase": "title_ready",
                                    "sub_phase_zh": "游戏已到标题画面",
                                    "elapsed_ms": elapsed_ms,
                                    "mods_ready_ms": tracker.mods_ready_ms,
                                    "title_ready_ms": title_ms,
                                    "boot_run_id": recorded_run_id,
                                }));
                                #[cfg(test)]
                                push_test_event(
                                    &test_events,
                                    "smapi_launch_update",
                                    8,
                                    8,
                                    &msg,
                                    &payload,
                                );
                                event(
                                    &app,
                                    "smapi_launch_update",
                                    "",
                                    8,
                                    8,
                                    &msg,
                                    payload,
                                );
                            } else if tracker.timed_out {
                                following = false;
                                if let Ok(saved) = boot_perf::finalize_and_persist_boot_run(
                                    &root,
                                    &boot_ctx,
                                    &tracker,
                                    "timeout",
                                    elapsed_ms,
                                ) {
                                    recorded_run_id = Some(saved.summary.run_id);
                                    boot_run_recorded = true;
                                }
                                let msg = "等待标题画面已超过 10 分钟，已停止启动计时（游戏仍在运行）";
                                let payload = Some(json!({
                                    "mods": tracker.loaded_mods,
                                    "packs": tracker.loaded_packs,
                                    "errors": tracker.error_count,
                                    "warnings": tracker.warn_count,
                                    "load_ms": tracker.mods_ready_ms,
                                    "phase": "timeout",
                                    "sub_phase": "timeout",
                                    "sub_phase_zh": msg,
                                    "elapsed_ms": elapsed_ms,
                                    "mods_ready_ms": tracker.mods_ready_ms,
                                    "title_ready_ms": Value::Null,
                                    "boot_run_id": recorded_run_id,
                                }));
                                #[cfg(test)]
                                push_test_event(
                                    &test_events,
                                    "smapi_launch_update",
                                    tracker.current_stage_order,
                                    8,
                                    msg,
                                    &payload,
                                );
                                event(
                                    &app,
                                    "smapi_launch_update",
                                    "",
                                    tracker.current_stage_order,
                                    8,
                                    msg,
                                    payload,
                                );
                            } else if changed {
                                let sub_zh = tracker.sub_phase_zh();
                                let payload = Some(json!({
                                    "mods": tracker.loaded_mods,
                                    "packs": tracker.loaded_packs,
                                    "errors": tracker.error_count,
                                    "warnings": tracker.warn_count,
                                    "load_ms": tracker.mods_ready_ms,
                                    "phase": "loading",
                                    "sub_phase": tracker.sub_phase,
                                    "sub_phase_zh": sub_zh,
                                    "elapsed_ms": elapsed_ms,
                                    "mods_ready_ms": tracker.mods_ready_ms,
                                    "title_ready_ms": Value::Null,
                                    "boot_run_id": Value::Null,
                                }));
                                #[cfg(test)]
                                push_test_event(
                                    &test_events,
                                    "smapi_launch_update",
                                    tracker.current_stage_order,
                                    8,
                                    &sub_zh,
                                    &payload,
                                );
                                event(
                                    &app,
                                    "smapi_launch_update",
                                    "",
                                    tracker.current_stage_order,
                                    8,
                                    &sub_zh,
                                    payload,
                                );
                            }
                        } else if tracker.tick_timers(elapsed_ms) && tracker.timed_out {
                            following = false;
                            if let Ok(saved) = boot_perf::finalize_and_persist_boot_run(
                                &root,
                                &boot_ctx,
                                &tracker,
                                "timeout",
                                elapsed_ms,
                            ) {
                                recorded_run_id = Some(saved.summary.run_id);
                                boot_run_recorded = true;
                            }
                            let msg = "等待标题画面已超过 10 分钟，已停止启动计时（游戏仍在运行）";
                            let payload = Some(json!({
                                "mods": tracker.loaded_mods,
                                "packs": tracker.loaded_packs,
                                "errors": tracker.error_count,
                                "warnings": tracker.warn_count,
                                "load_ms": tracker.mods_ready_ms,
                                "phase": "timeout",
                                "sub_phase": "timeout",
                                "sub_phase_zh": msg,
                                "elapsed_ms": elapsed_ms,
                                "mods_ready_ms": tracker.mods_ready_ms,
                                "title_ready_ms": Value::Null,
                                "boot_run_id": recorded_run_id,
                            }));
                            #[cfg(test)]
                            push_test_event(
                                &test_events,
                                "smapi_launch_update",
                                tracker.current_stage_order,
                                8,
                                msg,
                                &payload,
                            );
                            event(
                                &app,
                                "smapi_launch_update",
                                "",
                                tracker.current_stage_order,
                                8,
                                msg,
                                payload,
                            );
                        }
                    }
                }
            };

            let exit_elapsed_ms = started.elapsed().as_millis() as u64;
            // 若极快启动退出且已写出新日志，补读末尾并同步版本基线
            if !boot_run_recorded {
                if !log_started {
                    let cur_sig = boot_perf::file_signature(&log);
                    if cur_sig.is_some() && cur_sig != initial_log_sig {
                        log_started = true;
                    }
                }
                if log_started {
                    let _ = tracker.poll_file(&log, exit_elapsed_ms);
                    tracker.flush_partial(exit_elapsed_ms);
                    if !baseline_synced
                        && (tracker.game_version.is_some() || tracker.smapi_version.is_some())
                    {
                        pe_version::sync_baseline_from_smapi_log(
                            &root,
                            &game,
                            tracker.game_version.as_deref(),
                            tracker.smapi_version.as_deref(),
                        );
                    }
                }
            }

            // V1.5 F5-1：登记已退出 PID 并等待系统进程表排空残留进程（上限 1.5s，步进 50ms），
            // 确保前端收到退出事件回调 get_health / get_overview 时 game_running 必定为 false
            ops::wait_until_stopped(Some(pid), std::time::Duration::from_millis(1500)).await;

            // V1.4 + V1.5 F3 + V1.6 R：判定退出类型、流式解析本次读过的存档、记录不一致提醒与方案 A 历史快照
            let verdict = crash::record_exit_with_saves_and_context(
                &root,
                &logs,
                saves_dir.is_dir().then_some(saves_dir.as_path()),
                Some(&pre_save_mtimes),
                exit_code,
                launched,
                started.elapsed().as_secs(),
                Some(&sg_launch_ctx),
            );

            // 若在到达标题画面之前退出或闪退，补充落库一条状态准确的启动记录
            if !boot_run_recorded {
                let status = if tracker.reached_title_ready {
                    "completed"
                } else if verdict.kind == "crash" {
                    "crashed"
                } else {
                    "exited_before_title"
                };
                if let Ok(saved) = boot_perf::finalize_and_persist_boot_run(
                    &root,
                    &boot_ctx,
                    &tracker,
                    status,
                    exit_elapsed_ms,
                ) {
                    recorded_run_id = Some(saved.summary.run_id);
                }
            }

            // M3：立即向前端发出游戏退出事件与加载进度清零事件，绝不被 save-guard 同步阻塞
            let exit_payload = Some(json!({"game_running":false,"running":false,"exit":verdict}));
            let reset_payload = Some(json!({
                "phase": "exited",
                "mods": 0,
                "packs": 0,
                "errors": 0,
                "warnings": 0,
                "load_ms": Value::Null,
                "elapsed_ms": exit_elapsed_ms,
                "mods_ready_ms": tracker.mods_ready_ms,
                "title_ready_ms": tracker.title_ready_ms,
                "boot_run_id": recorded_run_id,
            }));
            #[cfg(test)]
            {
                push_test_event(
                    &test_events,
                    "game_status_changed",
                    0,
                    1,
                    &verdict.title_zh,
                    &exit_payload,
                );
                push_test_event(
                    &test_events,
                    "smapi_launch_update",
                    0,
                    0,
                    &verdict.title_zh,
                    &reset_payload,
                );
            }
            event(
                &app,
                "game_status_changed",
                "",
                0,
                1,
                &verdict.title_zh,
                exit_payload,
            );
            event(
                &app,
                "smapi_launch_update",
                "",
                0,
                0,
                &verdict.title_zh,
                reset_payload,
            );

            // 再把 save-guard 增量同步派回主 AppState 的 Engine 串行执行（复用热缓存，不新开 Engine，
            // 与立即再开游戏天然串行且绝不清理正在下载的 .part 文件），完成后由其推送 save_guard_updated
            if let Some(state) = runtime_weak.as_ref().and_then(std::sync::Weak::upgrade) {
                let _ = dispatch(state, "save_guard_exit_sync".into(), |e| {
                    e.refresh_save_guard_after_game_exit()
                })
                .await;
            }
        });
        Ok(result)
    }

    /// V1.5 F3：读取当前仍然有效的「存档与玩法方案不一致」提醒（若玩家已切到绑定方案或已解绑则自动消除）
    pub(super) fn current_save_profile_mismatch(
        &self,
    ) -> AppResult<Option<SaveProfileMismatchNotice>> {
        let Some(mut notice) = self
            .db
            .get::<SaveProfileMismatchNotice>("meta", crash::MISMATCH_META_KEY)?
        else {
            return Ok(None);
        };
        let mut profiles = self.list_profiles()?;
        profiles.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        let bound: Vec<&ModProfile> = profiles
            .iter()
            .filter(|p| p.bound_save_folder.as_deref() == Some(notice.save_folder.as_str()))
            .collect();
        // 若该存档已被全部解绑，或当前激活方案已属于该存档绑定的方案，则不一致已消除
        if bound.is_empty() || bound.iter().any(|p| p.is_active) {
            let _ = self.db.del("meta", crash::MISMATCH_META_KEY);
            return Ok(None);
        }
        notice.bound_profile_ids = bound.iter().map(|p| p.id.clone()).collect();
        notice.bound_profile_names = bound.iter().map(|p| p.name.clone()).collect();
        Ok(Some(notice))
    }

    /// 当玩家通过 `switch_profile` 切换到某个方案后，若该方案正是待处理提醒存档所绑定的方案，自动清除提醒
    pub(super) fn clear_mismatch_if_resolved(&self, switched_profile_id: &str) -> AppResult<()> {
        let Some(notice) = self
            .db
            .get::<SaveProfileMismatchNotice>("meta", crash::MISMATCH_META_KEY)?
        else {
            return Ok(());
        };
        let resolved = notice
            .bound_profile_ids
            .iter()
            .any(|id| id == switched_profile_id)
            || self
                .db
                .get::<ModProfile>("profiles", switched_profile_id)?
                .is_some_and(|p| {
                    p.bound_save_folder.as_deref() == Some(notice.save_folder.as_str())
                });
        if resolved {
            let _ = self.db.del("meta", crash::MISMATCH_META_KEY);
        }
        Ok(())
    }

    /// V1.5 F3：关闭或改绑「上次游玩存档与绑定方案不一致」提醒
    pub fn resolve_save_profile_mismatch(
        &mut self,
        p: ResolveSaveProfileMismatchRequest,
    ) -> AppResult<SimpleOk> {
        match p.action.as_str() {
            "dismiss" => {
                if self
                    .db
                    .get::<Value>("meta", crash::MISMATCH_META_KEY)?
                    .is_some()
                {
                    self.db.del("meta", crash::MISMATCH_META_KEY)?;
                }
                ok()
            }
            "rebind_to_played" => {
                let notice: SaveProfileMismatchNotice = self
                    .db
                    .get("meta", crash::MISMATCH_META_KEY)?
                    .ok_or_else(|| AppError::not_found("没有待处理的存档方案不一致提醒"))?;
                let played_id = notice
                    .played_profile_id
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        AppError::invalid("上次游玩时未选择任何玩法方案，无法直接改绑")
                    })?;
                leaf(&notice.save_folder)?;
                let mut target: ModProfile = self
                    .db
                    .get("profiles", &played_id)?
                    .ok_or_else(|| AppError::not_found("目标玩法方案已被删除"))?;
                let all_profiles: Vec<ModProfile> = self.db.all("profiles")?;
                self.db.transaction(|| {
                    for mut other in all_profiles {
                        if other.id != played_id
                            && other.bound_save_folder.as_deref()
                                == Some(notice.save_folder.as_str())
                        {
                            other.bound_save_folder = None;
                            other.updated_at = now();
                            self.db.put("profiles", &other.id, &other)?;
                        }
                    }
                    target.bound_save_folder = Some(notice.save_folder.clone());
                    target.updated_at = now();
                    self.db.put("profiles", &target.id, &target)?;
                    self.db.del("meta", crash::MISMATCH_META_KEY)?;
                    Ok(())
                })?;
                let _ = self.sync_save_guard_after_mutation();
                ok()
            }
            _ => Err(AppError::invalid(
                "不支持的处理动作，仅支持 dismiss 或 rebind_to_played",
            )),
        }
    }

    /// V1.5 F3：按指定存档自动匹配绑定的玩法方案、执行风险与版本预检、切换方案并备份启动游戏
    pub fn launch_for_save(&mut self, p: LaunchForSaveRequest) -> AppResult<LaunchForSaveResponse> {
        self.guard()?;
        if self.db.get::<Value>("bisect", "current")?.is_some() {
            return Err(AppError::invalid(
                "闪退排查中无法按存档切换玩法方案，请在排查页启动游戏，或结束排查后再试",
            ));
        }
        let save_dir = self.save_path(&p.save_folder)?;
        let info_path = checked(&save_dir, "SaveGameInfo")?;
        if !long_path(&save_dir).is_dir() || !long_path(&info_path).is_file() {
            return Err(AppError::not_found(format!(
                "找不到存档：{}",
                p.save_folder
            )));
        }
        validate_save_pair(&save_dir, &p.save_folder)?;
        let (farm_name, _) =
            crash::read_save_names(Some(Path::new(&self.cfg.public.saves_dir)), &p.save_folder);

        let mut profiles = self.list_profiles()?;
        profiles.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        let active_profile = profiles.iter().find(|x| x.is_active).cloned();
        let bound_profiles: Vec<ModProfile> = profiles
            .iter()
            .filter(|x| x.bound_save_folder.as_deref() == Some(p.save_folder.as_str()))
            .cloned()
            .collect();
        let binding_state = match bound_profiles.len() {
            0 => "unbound",
            1 => "single",
            _ => "multiple",
        }
        .to_owned();

        let chosen_id = p
            .chosen_profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(cid) = chosen_id {
            let Some(found) = profiles.iter().find(|x| x.id == cid) else {
                return Err(AppError::not_found(format!("找不到指定的玩法方案：{cid}")));
            };
            if found.bound_save_folder.as_deref() != Some(p.save_folder.as_str()) {
                return Err(AppError::invalid("指定的玩法方案未绑定该存档"));
            }
        }

        // 分支 1：该存档未绑定任何方案 -> 走 F2 版本检查后直接启动，并返回当前 active_profile 供前端询问是否绑定
        if binding_state == "unbound" {
            let (vc, _) = self.check_version_change_on_launch(p.acknowledge_version_change)?;
            if let Some(check) = vc {
                return Ok(LaunchForSaveResponse {
                    status: "needs_version_confirm".into(),
                    binding_state,
                    save_folder: p.save_folder,
                    farm_name,
                    active_profile,
                    version_change: Some(check),
                    message: "检测到游戏或 SMAPI 版本变化，请先确认是否继续启动".into(),
                    ..Default::default()
                });
            }
            if p.dry_run {
                return Ok(LaunchForSaveResponse {
                    status: "dry_run".into(),
                    binding_state,
                    save_folder: p.save_folder,
                    farm_name: farm_name.clone(),
                    active_profile,
                    message: format!(
                        "存档「{farm_name}」尚未绑定玩法方案，将按当前模组状态直接启动"
                    ),
                    ..Default::default()
                });
            }
            let should_backup = p
                .backup_save
                .unwrap_or(self.cfg.public.auto_backup_save_on_launch);
            let lr = self.launch_game_inner(
                LaunchGameRequest {
                    backup_bound_save: should_backup,
                    save_folder_override: Some(p.save_folder.clone()),
                    extra_args: p.extra_args,
                    acknowledge_version_change: p.acknowledge_version_change,
                    backup_all_saves: p.backup_all_saves,
                },
                Some(should_backup),
                "按存档启动前自动备份",
                Some(p.save_folder.as_str()),
            )?;
            if !lr.launched {
                return Ok(LaunchForSaveResponse {
                    status: "needs_version_confirm".into(),
                    binding_state,
                    save_folder: p.save_folder,
                    farm_name,
                    active_profile,
                    version_change: lr.version_change,
                    message: "启动前游戏版本发生变化，请再次确认。".into(),
                    ..Default::default()
                });
            }
            return Ok(LaunchForSaveResponse {
                status: "launched_unbound".into(),
                binding_state,
                save_folder: p.save_folder,
                farm_name: farm_name.clone(),
                active_profile,
                launch_result: Some(lr),
                message: format!("存档「{farm_name}」未绑定玩法方案，已按当前模组状态启动游戏"),
                ..Default::default()
            });
        }

        // 分支 2：该存档绑定了多个方案且玩家尚未选定 -> 返回候选方案列表
        if binding_state == "multiple" && chosen_id.is_none() {
            let count = bound_profiles.len();
            return Ok(LaunchForSaveResponse {
                status: "choose_profile".into(),
                binding_state,
                save_folder: p.save_folder,
                farm_name: farm_name.clone(),
                candidate_profiles: bound_profiles,
                active_profile,
                message: format!("存档「{farm_name}」绑定了 {count} 个玩法方案，请选择要用哪一个"),
                ..Default::default()
            });
        }

        // 分支 3：已确定唯一目标方案（single，或 multiple 已传合法 chosen_profile_id）
        let target_profile = match chosen_id {
            Some(cid) => bound_profiles
                .into_iter()
                .find(|x| x.id == cid)
                .ok_or_else(invalid)?,
            None => bound_profiles.into_iter().next().ok_or_else(invalid)?,
        };

        let preview_report = self.switch_profile(SwitchProfileRequest {
            profile_id: target_profile.id.clone(),
            dry_run: true,
        })?;

        // F1 存档内容风险确认拦截（复用 switch_profile dry_run 产出的 save_content_risks）
        if !preview_report.save_content_risks.is_empty() && !p.confirm_save_risk {
            return Ok(LaunchForSaveResponse {
                status: "needs_save_risk_confirm".into(),
                binding_state,
                save_folder: p.save_folder,
                farm_name,
                applied_profile: Some(target_profile),
                active_profile,
                switch_report: Some(preview_report),
                message: "切换玩法方案会停用往存档里加过内容的模组，请先确认风险".into(),
                ..Default::default()
            });
        }

        // F2 游戏或 SMAPI 版本变化拦截
        let (vc, _) = self.check_version_change_on_launch(p.acknowledge_version_change)?;
        if let Some(check) = vc {
            return Ok(LaunchForSaveResponse {
                status: "needs_version_confirm".into(),
                binding_state,
                save_folder: p.save_folder,
                farm_name,
                applied_profile: Some(target_profile),
                active_profile,
                switch_report: Some(preview_report),
                version_change: Some(check),
                message: "检测到游戏或 SMAPI 版本变化，请先确认是否继续启动".into(),
                ..Default::default()
            });
        }

        if p.dry_run {
            return Ok(LaunchForSaveResponse {
                status: "dry_run".into(),
                binding_state,
                save_folder: p.save_folder,
                farm_name: farm_name.clone(),
                applied_profile: Some(target_profile.clone()),
                active_profile,
                switch_report: Some(preview_report),
                message: format!(
                    "预检通过：将切换到方案「{}」、备份存档「{}」并启动游戏",
                    target_profile.name, farm_name
                ),
                ..Default::default()
            });
        }

        // 正式切换前先完成启动器、命令行参数与额外备份存档的存在性校验，防止半途切完方案却因找不到启动器而报错
        let game_dir = Path::new(&self.cfg.public.game_dir);
        let exe = checked(game_dir, "StardewModdingAPI.exe")?;
        if !exe.is_file() {
            return Err(AppError::not_found("找不到 StardewModdingAPI.exe"));
        }
        let _ = shell_words::split(
            p.extra_args
                .as_deref()
                .unwrap_or(&self.cfg.public.launch_args),
        )
        .map_err(|_| invalid())?;
        let extra_folder = p
            .extra_backup_save_folder
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(extra) = extra_folder {
            let extra_dir = self.save_path(extra)?;
            if !long_path(&extra_dir).is_dir()
                || !long_path(&checked(&extra_dir, "SaveGameInfo")?).is_file()
            {
                return Err(AppError::not_found(format!(
                    "找不到要额外备份的存档：{extra}"
                )));
            }
        }

        let extra_backup_created = if let Some(extra) = extra_folder {
            Some(self.backup_save(BackupSaveRequest {
                save_folder: extra.to_owned(),
                label: Some("切换玩法方案前备份".into()),
            })?)
        } else {
            None
        };

        // 若原本就处于目标方案且磁盘无目录漂移，跳过重命名与空切换事务
        let already_on_target = active_profile
            .as_ref()
            .is_some_and(|a| a.id == target_profile.id)
            && preview_report.enabled_count == 0
            && preview_report.disabled_count == 0;
        let final_report = if already_on_target {
            self.clear_mismatch_if_resolved(&target_profile.id)?;
            preview_report
        } else {
            self.switch_profile(SwitchProfileRequest {
                profile_id: target_profile.id.clone(),
                dry_run: false,
            })?
        };

        let launch = self.launch_game_inner(
            LaunchGameRequest {
                backup_bound_save: true,
                save_folder_override: Some(p.save_folder.clone()),
                extra_args: p.extra_args,
                acknowledge_version_change: p.acknowledge_version_change,
                backup_all_saves: p.backup_all_saves,
            },
            Some(true),
            "按存档启动前自动备份",
            Some(p.save_folder.as_str()),
        );
        // 只撤销此次启动实际创建的切换任务，不触碰早已激活的方案。
        if !launch.as_ref().is_ok_and(|lr| lr.launched) {
            if let Some(job_id) = final_report.job_id.clone() {
                if let Err(undo) = self.rollback_job(JobIdPayload {
                    job_id: job_id.clone(),
                }) {
                    return Err(AppError::with_details(
                        "IO_ERROR",
                        "游戏未启动，玩法方案也未能还原。请关闭游戏后在后悔药中核对本次方案切换。",
                        json!({"job_id":job_id,"launch":launch.err(),"rollback":undo}),
                    ));
                }
            }
            return Ok(LaunchForSaveResponse {
                status: "needs_version_confirm".into(),
                binding_state,
                save_folder: p.save_folder,
                farm_name,
                active_profile,
                version_change: launch?.version_change,
                message: "启动前游戏版本发生变化，请再次确认。".into(),
                ..Default::default()
            });
        }
        let lr = launch?;
        let applied = ModProfile {
            is_active: true,
            ..target_profile
        };

        Ok(LaunchForSaveResponse {
            status: "launched".into(),
            binding_state,
            save_folder: p.save_folder,
            farm_name: farm_name.clone(),
            applied_profile: Some(applied.clone()),
            active_profile: Some(applied.clone()),
            switch_report: Some(final_report),
            extra_backup_created,
            launch_result: Some(lr),
            message: format!(
                "已切换到方案「{}」、备份存档「{}」并启动游戏",
                applied.name, farm_name
            ),
            ..Default::default()
        })
    }
}

#[cfg(test)]
fn push_test_event(
    sinks: &(RawEventSink, FullEventSink),
    kind: &str,
    current: usize,
    total: usize,
    msg: &str,
    data: &Option<Value>,
) {
    sinks.0.lock().unwrap().push((kind.into(), data.clone()));
    sinks.1.lock().unwrap().push(AppEvent {
        event_type: kind.into(),
        job_id: None,
        current: current as u64,
        total: total as u64,
        message: msg.into(),
        timestamp: now(),
        data: data.clone(),
    });
}
