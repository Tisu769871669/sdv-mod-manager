use error::{AppError, AppResult};
use models::*;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};
use tauri::{Emitter, Manager, State};

macro_rules! re {
    ($s:literal) => {{
        static R: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($s).expect("常量正则"));
        &*R
    }};
}
mod app_update;
mod bisect;
mod boot_opt;
mod boot_perf;
mod catalog;
mod changelog;
mod compat;
mod config;
mod crash;
mod db;
mod deps;
pub mod error;
mod github_client;
mod http;
use http::{Redirects, RequestExt};
mod i18n_engine;
mod installer;
mod jsonc;
mod localization_overview;
pub mod models;
mod move_journal;
mod nexus_bundle;
mod nexus_client;
mod nxm;
mod ops;
mod options;
mod pe_version;
mod prereq;
mod preview;
mod profiles;
mod recovery;
mod save_content;
mod save_guard;
mod scanner;
mod scheduler;
use scheduler::{dispatch, AppState};
mod npc;
mod npc_look;
mod portraiture_hd;
mod sdv_glossary;
mod smapi_client;
mod smapi_log;
mod staging;
mod summaries;
mod update_flow;
mod visual;

fn txt(p: impl AsRef<Path>) -> String {
    p.as_ref().to_string_lossy().into_owned()
}
fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
fn stamp(p: &Path) -> AppResult<String> {
    Ok(chrono::DateTime::<chrono::Utc>::from(long_path(p).metadata()?.modified()?).to_rfc3339())
}
fn id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
fn ok() -> AppResult<SimpleOk> {
    Ok(SimpleOk {
        ok: true,
        message: None,
    })
}
fn invalid() -> AppError {
    AppError::invalid("无效的参数或目录")
}
fn unsafe_path() -> AppError {
    AppError::new("PATH_TRAVERSAL", "禁止越界路径、设备名或链接")
}
fn leaf(s: &str) -> AppResult<&str> {
    if s.is_empty()
        || s.ends_with(['.', ' '])
        || s.contains(['/', '\\', ':', '?', '*', '"', '|', '<', '>'])
        || s.chars().any(char::is_control)
        || re!(r"(?i)^(con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³]) *(?:\.|$)").is_match(s)
    {
        return Err(unsafe_path());
    }
    Ok(s)
}
/// Q5：本机已有的文件名（备份、回滚、覆盖安装时搬动旧文件用）。和 `leaf` 一样拒绝分隔符、
/// 保留字符、控制字符、设备名和 `.`/`..`，但允许以 `.` 或空格结尾：这类历史文件名
/// Windows 资源管理器建不出来，却可能由别的解压工具留下，配合 `long_path` 仍能原样读写。
fn leaf_existing(s: &str) -> AppResult<&str> {
    if s.trim_end_matches(['.', ' ']).is_empty()
        || s.contains(['/', '\\', ':', '?', '*', '"', '|', '<', '>'])
        || s.chars().any(char::is_control)
        || re!(r"(?i)^(con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³]) *(?:\.|$)").is_match(s)
    {
        return Err(unsafe_path());
    }
    Ok(s)
}
/// 同 `checked`，但逐段用 `leaf_existing`。只用于管理器自己的备份和本机已有的文件，不用于下载来的压缩包。
fn checked_existing(root: &Path, rel: &str) -> AppResult<PathBuf> {
    if !root.is_absolute() {
        return Err(invalid());
    }
    let mut p = root.to_owned();
    for part in rel.split(['/', '\\']) {
        p.push(leaf_existing(part)?);
        match long_path(&p).symlink_metadata() {
            Ok(m) if link(&m) => return Err(unsafe_path()),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(p)
}
/// 绝对路径的 `\\?\` 形式（Windows 不再规整路径，结尾的 `.` 和空格会原样保留）。
/// 已经是 `\\?\`/`\\.\` 形式、相对路径、带 `.`/`..` 段的返回 `None`。纯函数，便于在 Linux 上测。
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn verbatim(s: &str) -> Option<String> {
    if s.starts_with(r"\\?\") || s.starts_with(r"\\.\") || s.starts_with("//?/") {
        return None;
    }
    let s = s.replace('/', "\\");
    let (prefix, rest) = if let Some(unc) = s.strip_prefix(r"\\") {
        (r"\\?\UNC\".to_owned(), unc.to_owned())
    } else {
        let b = s.as_bytes();
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\' {
            (format!(r"\\?\{}", &s[..3]), s[3..].to_owned())
        } else {
            return None;
        }
    };
    let mut parts = vec![];
    for part in rest.split('\\').filter(|x| !x.is_empty()) {
        if part == "." || part == ".." {
            return None;
        }
        parts.push(part);
    }
    if prefix.ends_with("UNC\\") && parts.len() < 2 {
        return None;
    }
    Some(format!("{prefix}{}", parts.join("\\")))
}
/// Windows 上读写本机已有文件时用 `\\?\` 长路径，其他平台原样返回。
fn long_path(p: &Path) -> std::borrow::Cow<'_, Path> {
    #[cfg(windows)]
    {
        if let Some(v) = p.to_str().and_then(verbatim) {
            return std::borrow::Cow::Owned(PathBuf::from(v));
        }
    }
    std::borrow::Cow::Borrowed(p)
}
fn link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}
fn checked(root: &Path, rel: &str) -> AppResult<PathBuf> {
    if !root.is_absolute() {
        return Err(invalid());
    }
    let mut p = root.to_owned();
    for part in rel.split(['/', '\\']) {
        p.push(leaf(part)?);
        match p.symlink_metadata() {
            Ok(m) if link(&m) => return Err(unsafe_path()),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(p)
}
fn write_json(p: &Path, v: &impl serde::Serialize) -> AppResult<()> {
    let lp = long_path(p);
    let mut tmp = tempfile::NamedTempFile::new_in(lp.parent().ok_or_else(invalid)?)?;
    serde_json::to_writer_pretty(&mut tmp, v)?;
    tmp.as_file().sync_all()?;
    tmp.persist(&lp).map_err(|e| e.error)?;
    Ok(())
}
/// 退出作用域或显式关闭时按 `long_path` 清理临时目录，避免含尾随点或空格的子项在 Windows 上删不掉而残留。
pub(crate) struct LongTempDir(Option<PathBuf>);
impl LongTempDir {
    pub(crate) fn new_in(prefix: &str, dir: &Path) -> AppResult<Self> {
        let raw = tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(long_path(dir))?;
        let name = raw.keep().file_name().ok_or_else(invalid)?.to_owned();
        Ok(Self(Some(dir.join(name))))
    }
    pub(crate) fn path(&self) -> &Path {
        self.0.as_deref().expect("临时目录有效")
    }
    pub(crate) fn keep(mut self) -> PathBuf {
        self.0.take().expect("临时目录有效")
    }
}
impl Drop for LongTempDir {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = fs::remove_dir_all(long_path(&p));
        }
    }
}
fn block<T>(f: impl std::future::Future<Output = T>) -> T {
    tauri::async_runtime::block_on(f)
}
#[cfg(test)]
pub(crate) type RawEventSink = Arc<Mutex<Vec<(String, Option<Value>)>>>;
#[cfg(test)]
pub(crate) type FullEventSink = Arc<Mutex<Vec<AppEvent>>>;

struct Engine {
    session: Option<scheduler::Session>,
    /// 指向主 `AppState` 调度运行时的弱引用，供游戏退出等后台任务派回主 Engine 串行执行而不重开 Engine
    runtime: Option<std::sync::Weak<scheduler::Runtime>>,
    #[cfg(test)]
    events: RawEventSink,
    #[cfg(test)]
    full_events: FullEventSink,
    game_running: fn() -> bool,
    pub(crate) exe_path: PathBuf,
    pub(crate) app_update_ctl: Arc<app_update::AppUpdateController>,
    root: PathBuf,
    db: db::Db,
    cfg: config::Config,
    logs: PathBuf,
    http: nexus_client::Client,
    downloads: reqwest::Client,
    images: reqwest::Client,
    app: Option<tauri::AppHandle>,
    library: Option<scanner::Library>,
    local_glossary: Option<Vec<(String, String)>>,
    npc_cache: Option<Arc<npc::NpcCache>>,
    last_good_looks: Option<npc_look::LooksFile>,
    last_good_choices: Option<npc_look::ChoicesFile>,
    last_npc_look_cleaned: Vec<NpcLookCleanedChoice>,
    /// 角色换装：按当前模组库算好的外观候选（库失效或同步时清掉），避免图鉴汇总、详情、换装每次都重算
    npc_look_memo: Option<(String, Arc<npc_look::BuildLooksReport>)>,
    /// V1.6 R：`save_content` 内容指纹内存缓存（随库一起失效，供 `save_content_cache_v1` 复用）
    save_content_fp: Option<String>,
    /// V1.6 R：仅随会影响存档实体索引的模组变化而变化的细粒度指纹（供 `save_guard_cache` 复用）
    save_guard_fp: Option<String>,
    /// V1.6 R：全库内容键反查索引内存缓存（按 `save_guard_fp` 索引，多存档扫描共享一次建表）
    save_guard_index: Option<(String, Arc<save_guard::SaveContentLookupIndex>)>,
    /// V1.6 R：游戏运行期间有变更请求写 `save-guard.json` 时记为待写，待退出游戏后由主 Engine 统一同步
    save_guard_dirty: Arc<std::sync::atomic::AtomicBool>,
}
impl Engine {
    #[cfg(test)]
    fn open(root: PathBuf, cfg: config::Config, logs: PathBuf) -> AppResult<Self> {
        Self::open_with_exe(root, cfg, logs, None, ops::running)
    }

    fn open_with_exe(
        root: PathBuf,
        cfg: config::Config,
        logs: PathBuf,
        exe_override: Option<PathBuf>,
        game_running: fn() -> bool,
    ) -> AppResult<Self> {
        fs::create_dir_all(&root)?;
        for sub in [
            "staging",
            "backups",
            "vault",
            "trash",
            "save_backups",
            "thumbnails",
            "backups/configs",
            "boot_logs",
        ] {
            fs::create_dir_all(checked(&root, sub)?)?
        }
        let db = db::Db::open(&root)?;
        options::seed_exclusive_groups(&db)?;
        let exe_path = exe_override
            .unwrap_or_else(|| root.parent().unwrap_or(&root).join("SDV-Mod-Manager.exe"));
        let app_update_ctl = Arc::new(app_update::AppUpdateController::default());
        let engine = Self {
            session: None,
            runtime: None,
            downloads: github_client::download_client(std::time::Duration::from_secs(60))?,
            http: nexus_client::Client::new(Redirects::Api.client()?, &root),
            images: Redirects::Public.client()?,
            exe_path,
            app_update_ctl,
            root,
            db,
            cfg,
            logs,
            app: None,
            library: None,
            local_glossary: None,
            npc_cache: None,
            last_good_looks: None,
            last_good_choices: None,
            last_npc_look_cleaned: Vec::new(),
            npc_look_memo: None,
            save_content_fp: None,
            save_guard_fp: None,
            save_guard_index: None,
            save_guard_dirty: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            #[cfg(test)]
            events: Arc::default(),
            #[cfg(test)]
            full_events: Arc::default(),
            game_running,
        };
        engine.recover_moves()?;
        engine.recover_installs()?;
        // 一次性历史配对回写迁移与异常中断下载态清理（仅在真正启动管家时执行一次）
        engine.migrate_installed_pairings_once()?;
        engine.reset_stale_downloading_states()?;
        github_client::clean_downloads(&engine.root.join("staging"));
        github_client::clean_downloads(Path::new(&engine.cfg.public.downloads_dir));
        app_update::cleanup_app_update_remnants(&engine.exe_path, &engine.root);
        Ok(engine)
    }
    fn invalidate_library(&mut self) {
        self.library = None;
        self.local_glossary = None;
        self.npc_cache = None;
        self.npc_look_memo = None;
        self.save_content_fp = None;
        self.save_guard_fp = None;
        self.save_guard_index = None;
    }
    fn mods(&self) -> &Path {
        Path::new(&self.cfg.public.mods_dir)
    }
    fn get_settings(&self) -> AppResult<SettingsPublic> {
        Ok(self.cfg.public.clone())
    }
    fn detect_game_paths(&self) -> AppResult<DetectedPaths> {
        Ok(config::detect())
    }
    fn emit(
        &self,
        kind: &str,
        job: &str,
        current: usize,
        total: usize,
        msg: &str,
        data: Option<Value>,
    ) {
        #[cfg(test)]
        {
            self.events
                .lock()
                .unwrap()
                .push((kind.into(), data.clone()));
            self.full_events.lock().unwrap().push(AppEvent {
                event_type: kind.into(),
                job_id: (!job.is_empty()).then(|| job.into()),
                current: current as u64,
                total: total as u64,
                message: msg.into(),
                timestamp: now(),
                data: data.clone(),
            });
        }
        event(&self.app, kind, job, current, total, msg, data)
    }
}
fn event(
    app: &Option<tauri::AppHandle>,
    kind: &str,
    job: &str,
    current: usize,
    total: usize,
    msg: &str,
    data: Option<Value>,
) {
    if let Some(h) = app {
        let _ = h.emit(
            "app_event",
            AppEvent {
                event_type: kind.into(),
                job_id: (!job.is_empty()).then(|| job.into()),
                current: current as u64,
                total: total as u64,
                message: msg.into(),
                timestamp: now(),
                data,
            },
        );
    }
}

macro_rules! job_key {
    (scan_mods,$p:ident) => {{
        if $p.check_remote {
            "scan_mods"
        } else {
            "local:scan_mods"
        }
        .to_owned()
    }};
    (get_suite_guide,$p:ident) => {{
        if $p.fetch_remote_summary {
            "get_suite_guide"
        } else {
            "local:get_suite_guide"
        }
        .to_owned()
    }};
    (ingest_nxm_url,$p:ident) => {{
        let (n, f, _) = nxm::parse(&$p.nxm_url)?;
        format!("ingest_nxm_url:{n}:{f}")
    }};
    ($name:ident $(,$p:ident)?) => {
        stringify!($name).to_owned()
    };
}
#[cfg(test)]
mod tests;
macro_rules! commands {
($($name:ident($($p:ident:$ty:ty)?) -> $out:ty;)*)=>{
$(#[tauri::command]
async fn $name(state:State<'_,AppState>,$($p:$ty)?)->AppResult<$out>{
dispatch(state.inner().clone(),job_key!($name $(,$p)?),move|e|e.$name($($p)?)).await
})*
};
}
commands! {
sync_suite_summaries(payload:SyncSummariesRequest)->SyncSummariesResult;
translate_suite_summaries(payload:TranslateSummariesRequest)->TranslateSummariesResult;
save_suite_summary_zh(payload:SaveSuiteSummaryZhRequest)->SimpleOk;
fetch_suite_changelog(payload:FetchChangelogRequest)->SuiteChangelogResponse;
translate_suite_changelog(payload:TranslateChangelogRequest)->SuiteChangelogResponse;
search_nexus_mods(payload:NexusSearchRequest)->NexusSearchResponse;
get_nexus_mod_bundle(payload:NexusModIdPayload)->NexusModBundleResponse;
install_nexus_bundle(payload:InstallNexusBundleRequest)->InstallNexusBundleResponse;
list_suite_preview_assets(payload:PreviewAssetsRequest)->SuitePreviewResponse;
read_preview_images(payload:ReadPreviewImagesRequest)->HashMap<String,String>;
get_exclusive_comparison(payload:ExclusiveGroupIdPayload)->ExclusiveComparisonResponse;
get_suite_guide(payload:SuiteGuideRequest)->SuiteGuideResponse;
save_suite_note(payload:SaveSuiteNoteRequest)->SimpleOk;
list_all_hotkeys()->GlobalHotkeysResponse;
list_exclusive_groups()->Vec<ExclusiveGroup>;
save_exclusive_group(payload:SaveExclusiveGroupRequest)->ExclusiveGroup;
delete_exclusive_group(payload:ExclusiveGroupIdPayload)->SimpleOk;
select_exclusive_option(payload:SelectExclusiveOptionRequest)->ExclusiveSelectResult;
suggest_exclusive_candidates(payload:SuggestExclusiveRequest)->Vec<ExclusiveCandidate>;
create_playthrough_profile(payload:CreatePlaythroughRequest)->PlaythroughCreateResult;
get_avatar_batch(payload:SuiteKeysPayload)->HashMap<String,String>;
set_suite_avatar(payload:SetSuiteAvatarRequest)->AvatarResult;
sync_nexus_thumbnails(payload:SyncThumbnailsRequest)->SyncThumbnailsResult;
get_mod_configs(payload:SuiteKeyPayload)->SuiteConfigsResponse;
save_mod_config(payload:SaveModConfigRequest)->ModConfigFile;
restore_mod_config_backup(payload:UniqueIdPayload)->ModConfigFile;
get_health()->HealthStatus;
get_overview()->OverviewResponse;
scan_mods(payload:ScanRequest)->ScanResponse;
detect_game_paths()->DetectedPaths;
list_suites(payload:SuiteQuery)->SuiteListResponse;
get_suite_detail(payload:SuiteKeyPayload)->ModSuiteDetail;
preview_disable_impact(payload:DisableImpactRequest)->DisableImpactResponse;
toggle_mods(payload:ToggleModsRequest)->ToggleModsResult;
list_all_tags()->Vec<TagCount>;
set_suite_tags(payload:SetTagsRequest)->Vec<String>;
create_category_folder(payload:CreateCategoryRequest)->CategoryNode;
move_suite_category(payload:MoveCategoryRequest)->ModSuite;
uninstall_suites(payload:UninstallRequest)->JobReport;
list_trash()->Vec<TrashEntry>;
restore_trash(payload:TrashIdPayload)->JobReport;
purge_trash(payload:TrashIdPayload)->SimpleOk;
open_path_in_explorer(payload:PathPayload)->SimpleOk;
get_dependency_graph()->DependencyGraphResponse;
list_smapi_logs()->Vec<SmapiLogFileSummary>;
parse_smapi_log(payload:SmapiLogRequest)->SmapiLogReport;
list_profiles()->Vec<ModProfile>;
create_profile(payload:CreateProfileRequest)->ModProfile;
update_profile(payload:UpdateProfileRequest)->ModProfile;
delete_profile(payload:ProfileIdPayload)->SimpleOk;
switch_profile(payload:SwitchProfileRequest)->ProfileSwitchReport;
list_saves()->Vec<SaveGameInfo>;
backup_save(payload:BackupSaveRequest)->SaveBackupRecord;
list_save_backups(payload:OptionalSaveFolderPayload)->Vec<SaveBackupRecord>;
restore_save_backup(payload:SaveBackupIdPayload)->SimpleOk;
launch_game(payload:LaunchGameRequest)->LaunchGameResult;
set_suite_defer(payload:DeferSuiteRequest)->ModSuite;
get_update_queue()->UpdateQueueResponse;
list_pairings()->Vec<TranslationPairing>;
discover_pairings(payload:SuiteKeyPayload)->DiscoverPairingsResponse;
discover_pairings_batch(payload:BatchDiscoverRequest)->BatchDiscoverResponse;
save_pairing(payload:SavePairingRequest)->TranslationPairing;
delete_pairing(payload:PairingIdPayload)->SimpleOk;
export_pairings()->String;
import_pairings(payload:ImportPairingsRequest)->ImportPairingsResponse;
download_auto_github(payload:AutoGithubDownloadRequest)->DownloadBatchResult;
download_nexus_premium(payload:NexusPremiumDownloadRequest)->DownloadBatchResult;
ingest_nxm_url(payload:NxmIngestRequest)->StagingItem;
register_nxm_protocol()->NxmStatus;
unregister_nxm_protocol()->NxmStatus;
list_staging()->StagingListResponse;
stage_archive_paths(payload:StagePathsRequest)->Vec<StagingItem>;
scan_downloads_folder(payload:ScanFolderRequest)->Vec<StagingItem>;
update_staging_item(payload:UpdateStagingRequest)->StagingItem;
remove_staging_item(payload:StageIdPayload)->SimpleOk;
apply_staging(payload:ApplyStagingRequest)->InstallJobReport;
create_vault_snapshot(payload:VaultSnapshotRequest)->VaultSnapshotSummary;
list_vault_snapshots()->Vec<VaultSnapshotSummary>;
get_i18n_diff(payload:SuiteKeyPayload)->I18nDiffResponse;
update_i18n_entry(payload:UpdateI18nEntryRequest)->SimpleOk;
translate_i18n(payload:TranslateI18nRequest)->TranslateI18nResponse;
list_jobs()->Vec<JobRecord>;
rollback_job(payload:JobIdPayload)->JobReport;
rollback_jobs(payload:RollbackJobsRequest)->RollbackJobsResult;
get_last_game_exit()->Option<GameExitVerdict>;
bisect_preview(payload:BisectPreviewRequest)->BisectPreview;
bisect_start(payload:BisectStartRequest)->BisectState;
bisect_status()->Option<BisectState>;
bisect_answer(payload:BisectAnswerRequest)->BisectState;
bisect_restore_saves()->BisectState;
bisect_report()->BisectReport;
bisect_finish(payload:BisectFinishRequest)->BisectFinishResult;
get_settings()->SettingsPublic;
update_settings(payload:UpdateSettingsRequest)->SettingsPublic;
translate_compat_summaries(payload:TranslateCompatRequest)->TranslateCompatResult;
resolve_missing_deps()->MissingDepsResponse;
install_missing_deps(payload:InstallMissingDepsRequest)->InstallMissingDepsResponse;
upload_smapi_log(payload:UploadSmapiLogRequest)->UploadSmapiLogResponse;
apply_updates_batch(payload:ApplyUpdatesBatchRequest)->ApplyUpdatesBatchResponse;
mark_staging_pairings_up_to_date(payload:MarkStagingPairingsRequest)->MarkStagingPairingsResult;
adopt_i18n_wording(payload:AdoptI18nWordingRequest)->AdoptI18nWordingResult;
mark_queue_download_waiting(payload:QueueDownloadTrackRequest)->SimpleOk;
list_npcs()->NpcListResponse;
get_npc_detail(payload:NpcDetailRequest)->NpcDetailResponse;
get_npc_look_status()->NpcLookStatus;
install_npc_look_mod()->NpcLookModActionResult;
disable_npc_look_mod()->NpcLookModActionResult;
get_npc_look_summary()->NpcLookSummaryResponse;
get_npc_look_candidates(payload:NpcDetailRequest)->NpcLookCandidatesResponse;
set_npc_look_choice(payload:SetNpcLookChoiceRequest)->SetNpcLookChoiceResult;
reset_npc_look_choices(payload:ResetNpcLookChoicesRequest)->ResetNpcLookChoicesResult;
apply_npc_look_set_to_all(payload:ApplyNpcLookSetToAllRequest)->ApplyNpcLookSetToAllResult;
launch_for_save(payload:LaunchForSaveRequest)->LaunchForSaveResponse;
resolve_save_profile_mismatch(payload:ResolveSaveProfileMismatchRequest)->SimpleOk;
get_localization_overview()->LocalizationOverviewResponse;
get_app_update_status()->AppUpdateStatus;
check_app_update(payload:CheckAppUpdateRequest)->AppUpdateStatus;
download_app_update(payload:DownloadAppUpdateRequest)->AppUpdateDownloadResult;
cancel_app_update_download()->SimpleOk;
apply_app_update()->AppUpdateApplyResult;
rollback_app_update()->AppUpdateRollbackResult;
skip_app_update_version(payload:SkipAppUpdateRequest)->AppUpdateStatus;
restart_app()->SimpleOk;
get_save_guard_status()->SaveGuardStatusResponse;
inspect_save_mods(payload:InspectSaveModsRequest)->SaveModsDetailResponse;
sync_save_guard(payload:SyncSaveGuardRequest)->SyncSaveGuardResult;
list_boot_runs(payload:ListBootRunsRequest)->BootRunListResponse;
get_boot_run_detail(payload:BootRunDetailRequest)->BootRunDetailResponse;
preview_boot_optimizations()->BootOptimizationPreviewResponse;
apply_boot_optimization(payload:ApplyBootOptimizationRequest)->BootOptimizationActionResult;
revert_boot_optimization(payload:RevertBootOptimizationRequest)->BootOptimizationActionResult;
}
fn receive(app: &tauri::AppHandle, args: Vec<String>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    for nxm_url in args
        .into_iter()
        .skip(1)
        .filter(|v| v.to_ascii_lowercase().starts_with("nxm://"))
    {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = ingest_nxm_url(handle.state(), NxmIngestRequest { nxm_url }).await {
                event(&Some(handle), "nxm_received", "", 0, 1, &e.message, None)
            }
        });
    }
}
pub fn run() {
    // M4/S6：若由上一代管家重启拉起并带有 `--wait-pid <旧pid>`，先在初始化单实例锁、清理残留与打开数据库之前等旧进程完全退出（最多 10 秒）
    let startup_args: Vec<String> = std::env::args().collect();
    if let Some(parent_pid) = app_update::parse_wait_pid_arg(&startup_args) {
        let _ = app_update::wait_for_pid_exit(parent_pid, std::time::Duration::from_secs(10));
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            receive(app, args)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let current_exe = std::env::current_exe()?;
            let root = config::data_dir(
                &current_exe,
                std::env::var_os("SDV_MM_DATA_DIR").map(Into::into),
            );
            let path = checked(&root, "settings.json")?;
            let cfg = config::Config::load(&path, config::detect)?;
            let normalized_exe = app_update::normalize_runtime_exe_path(&current_exe);
            let mut engine = Engine::open_with_exe(
                root,
                cfg,
                config::logs(),
                Some(normalized_exe),
                ops::running,
            )?;
            // 仅 update-sandbox 测试构建：读环境变量指向本地假 Release（正式包不编译这一行）
            #[cfg(feature = "update-sandbox")]
            app_update::apply_update_sandbox_env(&engine.app_update_ctl);
            if !path.try_exists()? {
                write_json(&path, &engine.cfg)?;
            }
            engine.app = Some(app.handle().clone());
            let auto_check_on_startup = engine.cfg.public.auto_check_app_update;
            let shared_state = scheduler::Runtime::shared(engine);
            app.manage(shared_state.clone());
            receive(app.handle(), std::env::args().collect());
            // 仅在开启「启动时自动检查管家更新」时，延迟 3 秒在后台静默检查一次（命中 6 小时缓存时不发网络请求，错误静默忽略）
            if auto_check_on_startup {
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    let _ = dispatch(shared_state, "check_app_update".into(), |e| {
                        e.check_app_update(CheckAppUpdateRequest { force: false })
                    })
                    .await;
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sync_suite_summaries,
            translate_suite_summaries,
            save_suite_summary_zh,
            fetch_suite_changelog,
            translate_suite_changelog,
            search_nexus_mods,
            get_nexus_mod_bundle,
            install_nexus_bundle,
            list_suite_preview_assets,
            read_preview_images,
            get_exclusive_comparison,
            get_suite_guide,
            save_suite_note,
            list_all_hotkeys,
            list_exclusive_groups,
            save_exclusive_group,
            delete_exclusive_group,
            select_exclusive_option,
            suggest_exclusive_candidates,
            create_playthrough_profile,
            get_avatar_batch,
            set_suite_avatar,
            sync_nexus_thumbnails,
            get_mod_configs,
            save_mod_config,
            restore_mod_config_backup,
            get_health,
            get_overview,
            scan_mods,
            detect_game_paths,
            list_suites,
            get_suite_detail,
            preview_disable_impact,
            toggle_mods,
            list_all_tags,
            set_suite_tags,
            create_category_folder,
            move_suite_category,
            uninstall_suites,
            list_trash,
            restore_trash,
            purge_trash,
            open_path_in_explorer,
            get_dependency_graph,
            list_smapi_logs,
            parse_smapi_log,
            list_profiles,
            create_profile,
            update_profile,
            delete_profile,
            switch_profile,
            list_saves,
            backup_save,
            list_save_backups,
            restore_save_backup,
            launch_game,
            set_suite_defer,
            get_update_queue,
            list_pairings,
            discover_pairings,
            discover_pairings_batch,
            save_pairing,
            delete_pairing,
            export_pairings,
            import_pairings,
            download_auto_github,
            download_nexus_premium,
            ingest_nxm_url,
            register_nxm_protocol,
            unregister_nxm_protocol,
            list_staging,
            stage_archive_paths,
            scan_downloads_folder,
            update_staging_item,
            remove_staging_item,
            apply_staging,
            create_vault_snapshot,
            list_vault_snapshots,
            get_i18n_diff,
            update_i18n_entry,
            translate_i18n,
            list_jobs,
            rollback_job,
            rollback_jobs,
            get_last_game_exit,
            bisect_preview,
            bisect_start,
            bisect_status,
            bisect_answer,
            bisect_restore_saves,
            bisect_report,
            bisect_finish,
            get_settings,
            update_settings,
            translate_compat_summaries,
            resolve_missing_deps,
            install_missing_deps,
            upload_smapi_log,
            apply_updates_batch,
            mark_staging_pairings_up_to_date,
            adopt_i18n_wording,
            mark_queue_download_waiting,
            list_npcs,
            get_npc_detail,
            get_npc_look_status,
            install_npc_look_mod,
            disable_npc_look_mod,
            get_npc_look_summary,
            get_npc_look_candidates,
            set_npc_look_choice,
            reset_npc_look_choices,
            apply_npc_look_set_to_all,
            launch_for_save,
            resolve_save_profile_mismatch,
            get_localization_overview,
            get_app_update_status,
            check_app_update,
            download_app_update,
            cancel_app_update_download,
            apply_app_update,
            rollback_app_update,
            skip_app_update_version,
            restart_app,
            get_save_guard_status,
            inspect_save_mods,
            sync_save_guard,
            list_boot_runs,
            get_boot_run_detail,
            preview_boot_optimizations,
            apply_boot_optimization,
            revert_boot_optimization
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 SDV Mod Manager")
}
