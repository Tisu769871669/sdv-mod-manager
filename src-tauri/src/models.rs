//! SDV Mod Manager — M0 共享 IPC Serde 数据模型
//! 严格与 docs/IPC_CONTRACT.md 及 src/lib/ipc-types.ts 1:1 保持 snake_case 一致。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SimpleOk {
    pub ok: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppEvent {
    pub event_type: String,
    pub job_id: Option<String>,
    pub current: u64,
    pub total: u64,
    pub message: String,
    pub data: Option<serde_json::Value>,
    pub timestamp: String,
}

// ── A. Health, Overview & Environment ────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HealthStatus {
    pub status: String,
    pub version: String,
    pub platform: String,
    pub portable_data_dir: String,
    pub game_running: bool,
    pub active_profile_id: Option<String>,
    pub active_profile_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StardropDriftInfo {
    pub detected: bool,
    pub stardrop_path: Option<String>,
    pub active_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverviewCounts {
    pub total_manifests: u64,
    pub total_suites: u64,
    pub enabled_suites: u64,
    pub disabled_suites: u64,
    pub partial_suites: u64,
    pub base_updatable: u64,
    pub both_updatable_synced: u64,
    pub translation_lagging: u64,
    pub translation_only_update: u64,
    pub direct_cn_warning: u64,
    pub github_auto_updatable: u64,
    pub paired_translations: u64,
    pub overlay_unpaired: u64,
    pub deferred_count: u64,
    pub staged_archives: u64,
    pub missing_deps_count: u64,
    pub duplicate_ids_count: u64,
    pub smapi_error_count: u64,
    pub smapi_warning_count: u64,
    pub trash_count: u64,
    /// V1.3: SMAPI 官方兼容列表标为已损坏 / 已停更 / 已过时的套件数
    #[serde(default)]
    pub compat_broken_count: u64,
    /// V1.3: 有非官方修复版的套件数
    #[serde(default)]
    pub compat_unofficial_count: u64,
    /// 未暂缓的可更新套件总数（主计数，等于 base_updatable + translation_only_update）
    #[serde(default)]
    pub active_updatable: u64,
    /// 已暂缓但存在可用更新的套件数
    #[serde(default)]
    pub deferred_updatable: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryNode {
    pub name: String,
    pub total: u64,
    pub enabled: u64,
    pub disabled: u64,
    pub updatable: u64,
    pub issues: u64,
    pub disk_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverviewResponse {
    pub game_dir: String,
    pub mods_dir: String,
    pub saves_dir: String,
    pub smapi_log_path: Option<String>,
    pub portable_data_dir: String,
    pub game_version: Option<String>,
    pub smapi_installed_version: Option<String>,
    pub smapi_latest_version: Option<String>,
    pub smapi_update_url: Option<String>,
    pub smapi_update_available: bool,
    pub last_scan_at: Option<String>,
    pub last_scan_ms: Option<u64>,
    pub last_check_at: Option<String>,
    pub game_running: bool,
    pub nxm_registered: bool,
    pub nexus_account_mode: String,
    pub active_profile_id: Option<String>,
    pub active_profile_name: Option<String>,
    pub stardrop_path_mismatch: StardropDriftInfo,
    /// V1.5 F3：上次游玩存档与绑定方案不一致时的待处理提醒（无不一致或已处理时为 None）
    #[serde(default)]
    pub save_profile_mismatch: Option<SaveProfileMismatchNotice>,
    pub counts: OverviewCounts,
    pub categories: Vec<CategoryNode>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanRequest {
    #[serde(default)]
    pub check_remote: bool,
    #[serde(default)]
    pub check_paired_translations: bool,
    #[serde(default)]
    pub check_smapi: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanResponse {
    pub job_id: String,
    pub scan_ms: u64,
    pub overview: OverviewResponse,
    /// 本次扫描同步 looks.json 时清理掉的失效 NPC 外观选择（已回退默认）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npc_look_cleaned_choices: Vec<NpcLookCleanedChoice>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetectedPaths {
    pub game_dir: Option<String>,
    pub mods_dir: Option<String>,
    pub saves_dir: Option<String>,
    pub smapi_log_dir: Option<String>,
    pub seven_zip_path: Option<String>,
    pub game_version: Option<String>,
    pub smapi_version: Option<String>,
    pub stardrop_path_mismatch: StardropDriftInfo,
}

// ── B. Module 1: Mod Assets, Toggle, Tags, Move, Uninstall ───────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DependencyRef {
    pub unique_id: String,
    pub minimum_version: Option<String>,
    pub is_required: bool,
    pub is_content_pack_for: bool,
    pub resolved_suite_key: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModComponent {
    pub unique_id: String,
    pub name: String,
    pub author: String,
    pub installed_version: String,
    pub minimum_api_version: Option<String>,
    /// V1.5 F2：manifest 声明的最低星露谷游戏版本（MinimumGameVersion）
    #[serde(default)]
    pub minimum_game_version: Option<String>,
    pub rel_path: String,
    pub folder_name: String,
    pub category: String,
    pub enabled: bool,
    /// V1.5 F5-2：外层父模组或包装目录以 `.` 开头处于停用态（SMAPI 实际不会加载，不改 `enabled` 原口径，仅用于展示与停用计数）
    #[serde(default)]
    pub parent_disabled: bool,
    /// V1.5 F5-2：导致随父级停用的外层父模组名称或目录名
    #[serde(default)]
    pub disabled_parent_name: Option<String>,
    pub disk_bytes: u64,
    pub raw_update_keys: Vec<String>,
    pub normalized_update_keys: Vec<String>,
    pub is_subordinate: bool,
    pub has_config: bool,
    pub has_i18n_default: bool,
    pub has_i18n_zh: bool,
    pub zh_files: Vec<String>,
    pub zh_newer_than_manifest: bool,
    pub cjk_in_content_or_manifest: bool,
    /// `i18n/default.json` 本身是中文（玩家或汉化包直接覆盖了英文原文）
    #[serde(default)]
    pub cn_default_json: bool,
    /// i18n/ 与 config.json 之外的 JSON 值里直写了玩家可见的中文（不含注释、LogName、ConfigSchema）
    #[serde(default)]
    pub cjk_visible_json: bool,
    /// 是否为模组管家内置组件（如 SdvModManager.NpcLook）：不查更新、不进汉化流程、不进互斥组建议
    #[serde(default)]
    pub is_builtin: bool,
    pub dependencies: Vec<DependencyRef>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslationPairing {
    pub id: i64,
    pub suite_key: String,
    pub translation_kind: String,
    pub source_type: String,
    pub source_id: String,
    pub translation_unique_id: Option<String>,
    pub translation_name: String,
    pub translation_url: String,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub latest_file_id: Option<i64>,
    pub latest_file_name: Option<String>,
    pub updated_at: Option<String>,
    pub endorsements: i64,
    pub verified_by_user: bool,
    pub notes: String,
    /// 已安装对应的远端文件 ID（用于与 latest_file_id 精确比对）
    #[serde(default)]
    pub installed_file_id: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModSuite {
    #[serde(default)]
    pub summary_zh: Option<String>,

    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub has_local_avatar: bool,
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub primary_unique_id: String,
    pub author: String,
    pub installed_version: String,
    pub latest_version: Option<String>,
    pub enabled_state: String,
    pub enabled_count: u64,
    pub component_count: u64,
    pub disk_bytes: u64,
    pub last_load_ms: Option<u64>,
    pub tags: Vec<String>,
    pub has_base_update: bool,
    pub update_source: Option<String>,
    pub nexus_mod_id: Option<String>,
    pub github_repo: Option<String>,
    pub base_url: Option<String>,
    pub base_direct_file_url: Option<String>,
    pub auto_downloadable: bool,
    pub priority_tier: String,
    pub localization_mode: String,
    pub dual_track_status: String,
    pub direct_cn_risk: bool,
    pub deferred_until_translation: bool,
    pub smapi_status: String,
    pub smapi_message: Option<String>,
    /// V1.3: 结构化 SMAPI 官方兼容状态
    #[serde(default)]
    pub compat: SmapiCompat,
    pub missing_dep_count: u64,
    pub smapi_log_error_count: u64,
    pub smapi_log_warning_count: u64,
    pub missing_zh_keys: u64,
    pub changed_en_keys: u64,
    /// 是否为模组管家内置组件套件（不查更新、不进汉化流程、不进互斥组建议）
    #[serde(default)]
    pub is_builtin: bool,
    /// V1.5 F1：该套件是否会往存档里新增物品、地点、角色、建筑、作物或农场类型等内容
    #[serde(default)]
    pub adds_to_save: bool,
    /// V1.5 F1：按类别汇总的存档新增内容明细与面向玩家的大白话依据
    #[serde(default)]
    pub save_content: Vec<SaveContentEntry>,
    /// V1.5 F5-2：套件自身无实际可加载组件、但存在因外层父模组或目录停用而未生效的子组件（界面显示「随父模组停用」并计入停用数）
    #[serde(default)]
    pub parent_disabled: bool,
    /// V1.5 F5-2：导致随父级停用的父模组或外层目录显示名
    #[serde(default)]
    pub disabled_parent_name: Option<String>,
    pub components: Vec<ModComponent>,
    pub translation_pairings: Vec<TranslationPairing>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuiteQuery {
    pub search: Option<String>,
    pub category: Option<String>,
    pub enabled_filter: Option<String>,
    pub dual_track_status: Option<String>,
    pub localization_mode: Option<String>,
    pub priority_tier: Option<String>,
    pub tag: Option<String>,
    pub has_issues_only: Option<bool>,
    pub updatable_only: Option<bool>,
    pub has_pairing: Option<bool>,
    pub sort: Option<String>,
    /// V1.3: 兼容状态筛选。具体状态值，或 `problem`（broken/obsolete/abandoned）、`unofficial`（有非官方修复）
    #[serde(default)]
    pub compat_status: Option<String>,
    /// V1.5 F1：可选仅筛选会往存档里加东西的模组
    #[serde(default)]
    pub adds_to_save_only: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuiteListResponse {
    pub items: Vec<ModSuite>,
    pub total: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuiteKeyPayload {
    pub suite_key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DependentSummary {
    pub suite_key: String,
    pub display_name: String,
    pub unique_id: String,
    pub category: String,
    pub enabled: bool,
    pub via_dependency_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModSuiteDetail {
    pub suite: ModSuite,
    pub dependents: Vec<DependentSummary>,
    pub smapi_log_entries: Vec<SmapiLogEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DisableImpactRequest {
    pub target_type: String,
    pub targets: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DisableImpactResponse {
    pub target_component_count: u64,
    pub affected_dependents: Vec<DependentSummary>,
    /// V1.5 F1：本次停用涉及（含直接停用与连带失效）的会往存档里加东西的模组清单
    #[serde(default)]
    pub save_content_risks: Vec<SaveContentRiskItem>,
    /// V1.5 F1：当前激活玩法方案绑定的存档文件夹（无绑定时为 None，前端让玩家选要备份的存档）
    #[serde(default)]
    pub active_bound_save_folder: Option<String>,
    /// V1.5 F1：当前激活玩法方案绑定存档的农场名
    #[serde(default)]
    pub active_bound_save_farm_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToggleModsRequest {
    pub target_type: String,
    pub targets: Vec<String>,
    pub enable: bool,
    #[serde(default)]
    pub cascade_dependents: bool,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenamedPathPair {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToggleModsResult {
    pub job_id: Option<String>,
    pub changed_count: u64,
    pub skipped_count: u64,
    pub affected_dependents: Vec<DependentSummary>,
    pub renamed_paths: Vec<RenamedPathPair>,
    /// 本次启停同步 looks.json 时清理掉的失效 NPC 外观选择（已回退默认）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npc_look_cleaned_choices: Vec<NpcLookCleanedChoice>,
    /// V1.5 F1：停用（尤其 dry_run 预览）涉及的会往存档里加东西的模组风险清单
    #[serde(default)]
    pub save_content_risks: Vec<SaveContentRiskItem>,
    /// V1.5 F5-2：单独启用处于 `parent_disabled` 状态的子模组但父模组仍停用时的中文提醒
    #[serde(default)]
    pub parent_disabled_warning: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TagCount {
    pub tag: String,
    pub count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SetTagsRequest {
    pub suite_key: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MoveCategoryRequest {
    pub suite_key: String,
    pub target_category: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UninstallRequest {
    pub suite_keys: Vec<String>,
    #[serde(default)]
    pub include_orphan_translations: bool,
    /// V1.5 F1：为 true 时仅预览卸载涉及的存档内容风险与孤儿汉化包，不移动任何文件
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrashEntry {
    pub trash_id: String,
    pub job_id: String,
    pub suite_key: String,
    pub display_name: String,
    pub original_category: String,
    pub original_paths: Vec<String>,
    pub size_bytes: u64,
    pub deleted_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrashIdPayload {
    pub trash_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PathPayload {
    pub path: String,
}

// ── C. Module 2: Dependency Graph & SMAPI Log Doctor ─────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DepGraphNode {
    pub id: String,
    pub suite_key: Option<String>,
    pub display_name: String,
    pub category: Option<String>,
    pub enabled: bool,
    pub installed: bool,
    pub version: Option<String>,
    pub priority_tier: Option<String>,
    pub nexus_url: Option<String>,
    pub in_degree: u64,
    pub out_degree: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DepGraphEdge {
    pub from_id: String,
    pub to_id: String,
    pub is_required: bool,
    pub is_content_pack_for: bool,
    pub minimum_version: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DependencyIssue {
    pub issue_type: String,
    pub severity: String,
    pub suite_key: Option<String>,
    pub unique_id: String,
    pub mod_name: String,
    pub target_id: Option<String>,
    pub message: String,
    pub suggested_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DependencyGraphResponse {
    pub nodes: Vec<DepGraphNode>,
    pub edges: Vec<DepGraphEdge>,
    pub issues: Vec<DependencyIssue>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiLogFileSummary {
    pub filename: String,
    pub path: String,
    pub modified_at: String,
    pub size_bytes: u64,
    pub is_latest: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiLogRequest {
    pub log_path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiLogEntry {
    pub line_number: u64,
    pub timestamp: Option<String>,
    pub level: String,
    pub source: String,
    pub message: String,
    pub matched_suite_key: Option<String>,
    pub matched_suite_name: Option<String>,
    pub zh_hint: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiSkippedMod {
    pub name: String,
    pub reason: String,
    pub matched_suite_key: Option<String>,
    pub zh_hint: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiLoadTiming {
    pub mod_name: String,
    pub load_ms: u64,
    pub matched_suite_key: Option<String>,
    pub category: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiLogReport {
    pub log_path: String,
    pub modified_at: Option<String>,
    pub game_version: Option<String>,
    pub smapi_version: Option<String>,
    pub loaded_mod_count: u64,
    pub content_pack_count: u64,
    pub total_load_ms: Option<u64>,
    pub error_count: u64,
    pub warn_count: u64,
    pub alert_count: u64,
    pub skipped_count: u64,
    pub errors: Vec<SmapiLogEntry>,
    pub warnings: Vec<SmapiLogEntry>,
    pub alerts: Vec<SmapiLogEntry>,
    pub skipped_mods: Vec<SmapiSkippedMod>,
    pub load_times_top: Vec<SmapiLoadTiming>,
    /// V1.3: 规则库归并后的问题清单（同一问题多次出现合并计数）
    #[serde(default)]
    pub issues: Vec<SmapiLogIssue>,
    /// V1.6 Q 节：从启动到标题画面真正就绪的阶段耗时拆分与慢模组高置信度归因
    #[serde(default)]
    pub boot_timing: Option<BootTimingBreakdown>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiLogIssue {
    pub rule_id: String,
    pub severity: String,
    pub title_zh: String,
    pub what_zh: String,
    pub cause_zh: String,
    pub fix_zh: String,
    pub fix_kind: String,
    /// 修法按钮作用的套件（例如要启用的前置、要停用的重复项）
    pub fix_suite_keys: Vec<String>,
    pub suite_keys: Vec<String>,
    pub mod_names: Vec<String>,
    pub target_ids: Vec<String>,
    pub count: u64,
    pub line_numbers: Vec<u64>,
    pub sample: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UploadSmapiLogRequest {
    pub log_path: Option<String>,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default = "default_true")]
    pub redact_username: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UploadSmapiLogResponse {
    pub url: String,
    pub redacted: bool,
    pub size_bytes: u64,
    pub retention_note: String,
}

// ── D. Module 3: Profiles, Saves & Launcher ──────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub bound_save_folder: Option<String>,
    pub enabled_count: u64,
    pub disabled_count: u64,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateProfileRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub color: Option<String>,
    pub bound_save_folder: Option<String>,
    pub clone_from_profile_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateProfileRequest {
    pub profile_id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub bound_save_folder: Option<String>,
    #[serde(default)]
    pub recapture_current_state: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileIdPayload {
    pub profile_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SwitchProfileRequest {
    pub profile_id: String,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileSwitchReport {
    pub profile_id: String,
    pub profile_name: String,
    pub job_id: Option<String>,
    pub enabled_count: u64,
    pub disabled_count: u64,
    pub unchanged_count: u64,
    pub missing_components: Vec<String>,
    /// 本次切换预设同步 looks.json 时清理掉的失效 NPC 外观选择
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npc_look_cleaned_choices: Vec<NpcLookCleanedChoice>,
    /// V1.5 F1：切换到目标方案时将被停用的模组里会往存档里加东西的清单（dry_run 预览时供前端弹确认）
    #[serde(default)]
    pub save_content_risks: Vec<SaveContentRiskItem>,
    /// V1.5 F1：切换前当前激活方案绑定的存档文件夹（供「先备份存档再停用/切换」自动定位）
    #[serde(default)]
    pub active_bound_save_folder: Option<String>,
    /// V1.5 F1：切换前当前激活方案绑定存档的农场名
    #[serde(default)]
    pub active_bound_save_farm_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveGameInfo {
    pub folder_name: String,
    pub path: String,
    pub farm_name: String,
    pub farmer_name: String,
    pub days_played: Option<u64>,
    pub game_version: Option<String>,
    pub size_bytes: u64,
    pub last_played_at: String,
    pub backup_count: u64,
    pub bound_profile_ids: Vec<String>,
    /// V1.5 F3：与 `bound_profile_ids` 对应的已绑定玩法方案名称列表
    #[serde(default)]
    pub bound_profile_names: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupSaveRequest {
    pub save_folder: String,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OptionalSaveFolderPayload {
    pub save_folder: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveBackupRecord {
    pub backup_id: String,
    pub save_folder: String,
    pub farm_name: String,
    pub label: String,
    pub archive_path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveBackupIdPayload {
    pub backup_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LaunchGameRequest {
    #[serde(default)]
    pub backup_bound_save: bool,
    pub save_folder_override: Option<String>,
    pub extra_args: Option<String>,
    /// V1.5 F2：玩家在版本变化检查框里确认「仍然启动」或「先备份全部存档再启动」时传 true，后端更新 DLL 指纹基线并继续启动
    #[serde(default)]
    pub acknowledge_version_change: bool,
    /// V1.5 F2：版本变化确认时勾选「先备份全部存档再启动」设为 true，启动前为全部存档各打一份备份
    #[serde(default)]
    pub backup_all_saves: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LaunchGameResult {
    pub launched: bool,
    pub pid: Option<u32>,
    pub backup_created: Option<SaveBackupRecord>,
    pub warning: Option<String>,
    /// V1.5 F2：`backup_all_saves` 为 true 时本次批量创建的全部存档备份记录
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backups_created: Vec<SaveBackupRecord>,
    /// V1.5 F2：检测到游戏或 SMAPI DLL 指纹变化且尚未确认时返回检查结果（此时 `launched = false`，同一版本变化仅拦一次）
    #[serde(default)]
    pub version_change: Option<VersionChangeCheck>,
}

/// V1.4：一次游戏退出的判断（正常退出 / 闪退 / 说不准）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameExitVerdict {
    pub exit_id: String,
    /// `normal` / `crash` / `uncertain`
    pub kind: String,
    pub title_zh: String,
    /// 判断依据（给玩家看的中文短句）
    pub reasons: Vec<String>,
    pub exit_code: Option<i64>,
    /// 退出码的显示形式（大数字显示成 0xC0000005）
    pub exit_code_text: Option<String>,
    pub run_secs: u64,
    pub launched_at: String,
    pub exited_at: String,
    /// 本次运行期间 SMAPI 写了 `ErrorLogs/SMAPI-crash.txt`
    pub crash_log_found: bool,
    /// 日志显示模组已经加载完
    pub mods_loaded: bool,
    /// 日志里最后几条报错
    pub excerpt: Vec<String>,
    /// 数据目录下留的日志副本（相对路径）
    pub log_snapshot: Option<String>,
    /// V1.5 F3：本次运行期间从 SMAPI 日志（或存档修改时间兜底）识别到的已读取存档文件夹名
    #[serde(default)]
    pub loaded_save_folders: Vec<String>,
    /// V1.5 F3：若本次游玩了绑定其他方案的存档，退出时记录并带回的不一致提醒
    #[serde(default)]
    pub save_profile_mismatch: Option<SaveProfileMismatchNotice>,
}

// ── E. Module 5: Dual-Track Updates, Staging, i18n Workshop & Vault ──────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeferSuiteRequest {
    pub suite_key: String,
    pub deferred: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueueTranslationLink {
    #[serde(default)]
    pub changelog_note: Option<String>,

    pub pairing_id: i64,
    pub name: String,
    pub source_type: String,
    pub source_id: String,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub file_id: Option<i64>,
    pub url: String,
    pub direct_file_url: Option<String>,
    /// 已安装对应的远端文件 ID
    #[serde(default)]
    pub installed_file_id: Option<i64>,
    /// 该汉化配对当前是否需要更新
    #[serde(default)]
    pub has_update: bool,
    /// N 网未找到可自动下载文件时标记为 true，提示用户手动选文件
    #[serde(default)]
    pub needs_manual_file_selection: bool,
    /// 需要手动选文件时的中文原因说明
    #[serde(default)]
    pub manual_selection_reason: Option<String>,
    /// 该汉化条目的下载进度状态：`idle` | `waiting_browser` | `downloading` | `ready` | `installed`
    #[serde(default = "default_idle")]
    pub download_status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueueItem {
    #[serde(default)]
    pub changelog_entries: Vec<ChangelogVersionBlock>,
    #[serde(default)]
    pub changelog_zh: Option<String>,
    #[serde(default)]
    pub changelog_source: Option<String>,

    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub priority_tier: String,
    pub installed_version: String,
    pub latest_version: Option<String>,
    pub dual_track_status: String,
    pub direct_cn_risk: bool,
    pub deferred_until_translation: bool,
    pub auto_download_via: Option<String>,
    pub nexus_mod_id: Option<String>,
    pub base_file_id: Option<i64>,
    pub base_url: Option<String>,
    pub base_direct_file_url: Option<String>,
    pub translation_links: Vec<QueueTranslationLink>,
    /// V1.3: `official` 作者发布的新版；`unofficial` 仅有他人制作的非官方修复版
    #[serde(default)]
    pub update_kind: String,
    #[serde(default)]
    pub unofficial_url: Option<String>,
    #[serde(default)]
    pub unofficial_version: Option<String>,
    /// 队列整行聚合下载进度状态：`idle` | `waiting_browser` | `downloading` | `ready` | `installed`
    #[serde(default = "default_idle")]
    pub download_status: String,
    /// 本体文件的下载进度状态：`idle` | `waiting_browser` | `downloading` | `ready` | `installed`
    #[serde(default = "default_idle")]
    pub base_download_status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueueGroup {
    pub priority_tier: String,
    pub items: Vec<QueueItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateQueueResponse {
    pub items: Vec<QueueItem>,
    pub total: u64,
    pub groups: Vec<QueueGroup>,
    /// 未暂缓的可立即更新数量
    #[serde(default)]
    pub active_total: u64,
    /// 已暂缓的数量
    #[serde(default)]
    pub deferred_total: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PairingCandidate {
    pub source_type: String,
    pub source_id: String,
    pub translation_kind: String,
    pub name: String,
    pub version: Option<String>,
    pub author: String,
    pub summary: String,
    pub endorsements: i64,
    pub updated_at: Option<String>,
    pub url: String,
    pub match_reason: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiscoverPairingsResponse {
    pub suite_key: String,
    pub candidates: Vec<PairingCandidate>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatchDiscoverRequest {
    pub suite_keys: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub only_unpaired_overlay: bool,
    #[serde(default = "default_limit")]
    pub limit: u64,
}

fn default_true() -> bool {
    true
}

fn default_limit() -> u64 {
    20
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatchDiscoverItem {
    pub suite_key: String,
    pub display_name: String,
    pub top_candidate: Option<PairingCandidate>,
    pub candidates_count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatchDiscoverResponse {
    pub job_id: String,
    pub processed: u64,
    pub discovered: u64,
    pub items: Vec<BatchDiscoverItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavePairingRequest {
    pub suite_key: String,
    pub translation_kind: String,
    pub source_type: String,
    pub source_id: String,
    pub translation_unique_id: Option<String>,
    pub translation_name: String,
    pub translation_url: String,
    pub installed_version: Option<String>,
    pub notes: Option<String>,
    /// 可选传入已确认的已装文件 ID
    #[serde(default)]
    pub installed_file_id: Option<i64>,
    /// 是否由用户明确确认了 installed_version（为 false 时不把 Nexus 模组页版本误作已装版本）
    #[serde(default)]
    pub confirm_installed_version: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PairingIdPayload {
    pub pairing_id: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportPairingsRequest {
    pub json_content: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportPairingsResponse {
    pub imported: u64,
    pub updated: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AutoGithubDownloadRequest {
    pub suite_keys: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub auto_stage: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NexusDownloadTarget {
    pub nexus_mod_id: String,
    pub file_id: i64,
    pub role: String,
    pub suite_key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NexusPremiumDownloadRequest {
    pub items: Vec<NexusDownloadTarget>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadBatchResult {
    pub job_id: String,
    pub succeeded: u64,
    pub failed: u64,
    pub staged_items: Vec<StagingItem>,
    pub errors: Vec<String>,
    /// 因同源已装且仍为最新而被跳过的数量
    #[serde(default)]
    pub skipped: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NxmIngestRequest {
    pub nxm_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NxmStatus {
    pub registered: bool,
    pub command: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StagingItem {
    pub stage_id: String,
    pub filename: String,
    pub source_path: String,
    pub size_bytes: u64,
    pub role: String,
    pub order_index: i64,
    pub matched_suite_key: Option<String>,
    pub matched_suite_name: Option<String>,
    pub target_category: Option<String>,
    pub detected_version: Option<String>,
    pub manifests_found: Vec<String>,
    pub zh_files_found: Vec<String>,
    pub nested_flattened: bool,
    pub direct_cn_warning: bool,
    pub target_dirs: Vec<String>,
    pub status: String,
    pub conflict_note: Option<String>,
    /// 持久化来源键（如 `nexus:28436:175890` 或 `github:...`），用于回写配对与防重复下载
    #[serde(default)]
    pub source_key: Option<String>,
    /// 同源关联的全部套件键（防止多目标合集包去重时丢失其他 suite_key）
    #[serde(default)]
    pub linked_suite_keys: Vec<String>,
    /// 多目标汉化合集包的逐目录匹配与勾选清单
    #[serde(default)]
    pub sub_targets: Vec<StagingSubTarget>,
    /// V1.5：无 manifest 纯图片包识别为 Portraiture 立绘包时的结构化详情与确认态
    #[serde(default)]
    pub portraiture_pack: Option<StagingPortraiturePack>,
}

/// Portraiture 散图包安装前的文件名大小写/扩展名自动修正预览条目
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortraitureRenamePreview {
    /// 压缩包内原始相对路径
    pub from_rel_path: String,
    /// 自动规范化后的目标文件名（小写扩展名 + 标准 NPC 内部名大小写）
    pub to_filename: String,
    /// 修正原因中文说明
    pub reason: String,
}

/// Portraiture 散图包中单个目标立绘文件夹的安装计划（兼容单文件夹与 Option A/B 并列多文件夹）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortraitureSubFolderPlan {
    /// 子包标识（单文件夹包固定为 `"default"`）
    pub sub_id: String,
    /// 压缩包内来源子目录（根目录散图为空串）
    pub source_subdir: String,
    /// 目标文件夹名（落点为 `Mods/<Portraiture>/Portraits/<target_folder>/`）
    pub target_folder: String,
    /// 是否勾选安装
    pub selected: bool,
    /// 本地目标文件夹是否已存在
    pub already_exists: bool,
    /// 匹配到的有效立绘图片数量
    pub valid_image_count: u64,
    /// 匹配到的已知 NPC 内部名列表（去重排序）
    pub matched_npcs: Vec<String>,
    /// 代表性单格像素边长（如 256 表示 512 宽高清立绘，64 表示 128 宽普通分辨率）
    #[serde(default)]
    pub sample_tile_size: Option<u32>,
    /// 安装时将自动执行的文件名大小写/扩展名修正列表
    #[serde(default)]
    pub planned_renames: Vec<PortraitureRenamePreview>,
    /// 将被跳过的说明/预览杂项文件数
    #[serde(default)]
    pub ignored_file_count: u64,
}

/// 暂存区无 manifest 的 Portraiture 散图立绘包识别结果与确认状态
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagingPortraiturePack {
    /// 特征综合打分（0~100，>= 60 识别为 Portraiture 立绘包候选）
    pub confidence_score: u32,
    /// 命中特征的中文理由列表
    #[serde(default)]
    pub reasons: Vec<String>,
    /// 依赖缺失或潜在误判风险提示列表
    #[serde(default)]
    pub warnings: Vec<String>,
    /// 本机当前是否已安装 Portraiture 本体
    pub portraiture_installed: bool,
    /// 本机 Portraiture 本体当前是否处于启用态
    pub portraiture_enabled: bool,
    /// Portraiture 本体在 `Mods/` 下的相对路径（未安装时默认为 `"Portraiture"`）
    pub portraiture_rel_path: String,
    /// 玩家是否已在暂存区点击确认（未确认前 `StagingItem.status` 保持 `"needs_review"`）
    pub confirmed: bool,
    /// 未安装 Portraiture 时，玩家是否确认仍然直接放入 `Mods/Portraiture/Portraits/`
    #[serde(default)]
    pub allow_without_portraiture: bool,
    /// 计划安装的文件夹列表
    #[serde(default)]
    pub folders: Vec<PortraitureSubFolderPlan>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StagingListResponse {
    pub watch_dir: String,
    pub watch_enabled: bool,
    pub items: Vec<StagingItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StagePathsRequest {
    pub paths: Vec<String>,
    pub default_category: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanFolderRequest {
    pub folder: Option<String>,
    #[serde(default = "default_days")]
    pub days: u64,
}

fn default_days() -> u64 {
    7
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateStagingRequest {
    pub stage_id: String,
    pub role: Option<String>,
    pub matched_suite_key: Option<String>,
    pub target_category: Option<String>,
    /// 按 sub_id 更新合集包子目标勾选态
    #[serde(default)]
    pub sub_target_selections: Option<std::collections::HashMap<String, bool>>,
    /// 按 sub_id 手动指定无法唯一匹配子目标对应的本地组件 rel_path
    #[serde(default)]
    pub sub_target_overrides: Option<std::collections::HashMap<String, String>>,
    /// V1.5：确认（`true`）或撤销确认（`false`）按 Portraiture 散图立绘包安装
    #[serde(default)]
    pub confirm_portraiture_pack: Option<bool>,
    /// V1.5：按 `sub_id` 自定义修改 Portraiture 目标文件夹名
    #[serde(default)]
    pub portraiture_folder_names: Option<std::collections::HashMap<String, String>>,
    /// V1.5：按 `sub_id` 勾选或取消并列可选立绘子文件夹
    #[serde(default)]
    pub portraiture_folder_selections: Option<std::collections::HashMap<String, bool>>,
    /// V1.5：本机未安装 Portraiture 时，玩家确认仍然放入 `Mods/Portraiture/Portraits/`
    #[serde(default)]
    pub allow_without_portraiture: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StageIdPayload {
    pub stage_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyStagingRequest {
    pub stage_ids: Vec<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub allow_direct_cn_overwrite: bool,
    #[serde(default = "default_i18n_strategy")]
    pub i18n_strategy: String,
}

fn default_i18n_strategy() -> String {
    "merge_missing".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallActionResult {
    pub stage_id: String,
    pub filename: String,
    pub role: String,
    pub target_dirs: Vec<String>,
    pub status: String,
    pub preserved_configs: u64,
    pub merged_i18n_keys: u64,
    pub message: String,
    /// `merge_missing` 保留旧中文时，新版有不同措辞但未采用的词条数
    #[serde(default)]
    pub skipped_wording_diff_count: u64,
    /// 新版有不同措辞但未采用的词条明细
    #[serde(default)]
    pub wording_diffs: Vec<I18nWordingDiffItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallJobReport {
    pub job_id: String,
    pub dry_run: bool,
    pub installed_count: u64,
    pub blocked_count: u64,
    pub error_count: u64,
    pub backup_path: Option<String>,
    pub results: Vec<InstallActionResult>,
    /// 本次任务中新版有不同措辞但未采用的总条数
    #[serde(default)]
    pub skipped_wording_diff_count: u64,
    /// 本次安装/更新同步 looks.json 时清理掉的失效 NPC 外观选择
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npc_look_cleaned_choices: Vec<NpcLookCleanedChoice>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VaultSnapshotRequest {
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VaultSnapshotSummary {
    pub snapshot_id: String,
    pub label: String,
    pub source: String,
    pub mod_count: u64,
    pub file_count: u64,
    pub size_bytes: u64,
    pub created_at: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct I18nEntryDiff {
    pub key: String,
    pub en_value: String,
    pub zh_value: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct I18nComponentDiff {
    pub unique_id: String,
    pub component_name: String,
    pub rel_path: String,
    pub file: String,
    pub zh_file: String,
    pub missing_keys: u64,
    pub changed_en_keys: u64,
    pub preserved_keys: u64,
    pub total_keys: u64,
    pub coverage_pct: f64,
    pub entries: Vec<I18nEntryDiff>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct I18nDiffResponse {
    pub suite_key: String,
    pub display_name: String,
    pub components: Vec<I18nComponentDiff>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateI18nEntryRequest {
    pub unique_id: String,
    pub file: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslateI18nRequest {
    pub suite_keys: Vec<String>,
    pub engine: String,
    pub mode: String,
    #[serde(default = "default_true")]
    pub dry_run: bool,
    #[serde(default = "default_max_keys")]
    pub max_keys: u64,
}

fn default_max_keys() -> u64 {
    200
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslatedPreviewItem {
    pub unique_id: String,
    pub file: String,
    pub key: String,
    pub en_value: String,
    pub old_zh: Option<String>,
    pub new_zh: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslateI18nResponse {
    pub job_id: String,
    pub dry_run: bool,
    pub engine_used: String,
    pub translated_count: u64,
    pub items: Vec<TranslatedPreviewItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobRecord {
    pub job_id: String,
    pub job_type: String,
    pub summary: String,
    pub affected_count: u64,
    pub status: String,
    pub can_rollback: bool,
    pub duration_ms: u64,
    pub created_at: String,
    pub details_json: Option<String>,
}

/// V1.4：一次撤销一批事务
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RollbackJobsRequest {
    pub job_ids: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RollbackJobsResult {
    /// 这次撤掉的（从晚到早）
    pub rolled_back: Vec<String>,
    /// 之前已经撤销过、这次跳过的
    pub already_undone: Vec<String>,
    /// 撤到这一个时失败，后面的都没动
    pub failed_job_id: Option<String>,
    /// 失败原因（给玩家看的）
    pub message: String,
    /// 没撤成的（含失败的那个）
    pub remaining: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobIdPayload {
    pub job_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JobReport {
    pub job_id: String,
    pub status: String,
    pub affected_count: u64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orphan_translations: Option<Vec<ModSuite>>,
    /// 本次卸载/还原/回滚同步 looks.json 时清理掉的失效 NPC 外观选择
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npc_look_cleaned_choices: Vec<NpcLookCleanedChoice>,
    /// V1.5 F1：卸载预览（`dry_run = true`）标记
    #[serde(default)]
    pub dry_run: bool,
    /// V1.5 F1：卸载目标及连带失效模组中会往存档里加东西的清单
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub save_content_risks: Vec<SaveContentRiskItem>,
}

// ── F. Portable Settings ─────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsPublic {
    pub game_dir: String,
    pub mods_dir: String,
    pub saves_dir: String,
    pub downloads_dir: String,
    pub watch_downloads: bool,
    pub seven_zip_path: String,
    pub has_nexus_api_key: bool,
    pub nexus_account_mode: String,
    pub has_github_token: bool,
    pub llm_base_url: String,
    pub llm_model: String,
    pub has_llm_api_key: bool,
    pub ollama_base_url: String,
    pub ollama_model: String,
    pub default_i18n_strategy: String,
    pub preserve_config_json: bool,
    pub auto_backup_save_on_launch: bool,
    pub launch_args: String,
    pub default_new_mod_category: String,
    /// 收到 N 网 nxm:// 下载后，能确定的常规更新/汉化是否自动安装（默认关闭）
    #[serde(default)]
    pub auto_install_nxm_ready: bool,
    /// 启动时是否自动检查管家新版本（默认开启；关闭后启动不再自动检查，手动检查照常可用）
    #[serde(default = "default_true")]
    pub auto_check_app_update: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateSettingsRequest {
    pub game_dir: Option<String>,
    pub mods_dir: Option<String>,
    pub saves_dir: Option<String>,
    pub downloads_dir: Option<String>,
    pub watch_downloads: Option<bool>,
    pub seven_zip_path: Option<String>,
    pub nexus_api_key: Option<String>,
    pub github_token: Option<String>,
    pub llm_base_url: Option<String>,
    pub llm_model: Option<String>,
    pub llm_api_key: Option<String>,
    pub ollama_base_url: Option<String>,
    pub ollama_model: Option<String>,
    pub default_i18n_strategy: Option<String>,
    pub preserve_config_json: Option<bool>,
    pub auto_backup_save_on_launch: Option<bool>,
    pub launch_args: Option<String>,
    pub default_new_mod_category: Option<String>,
    /// 收到 N 网 nxm:// 下载后自动安装确定项开关
    pub auto_install_nxm_ready: Option<bool>,
    /// 启动时自动检查管家新版本开关（默认 true）
    pub auto_check_app_update: Option<bool>,
}

fn default_group_icon() -> String {
    "layers".into()
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExclusiveGroup {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub allow_none: bool,
    pub is_builtin: bool,
    pub member_suite_keys: Vec<String>,
    pub active_suite_key: Option<String>,
    pub conflict_suite_keys: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveExclusiveGroupRequest {
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_group_icon")]
    pub icon: String,
    #[serde(default = "default_true")]
    pub allow_none: bool,
    pub member_suite_keys: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExclusiveGroupIdPayload {
    pub group_id: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SelectExclusiveOptionRequest {
    pub group_id: String,
    pub selected_suite_key: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExclusiveSelectResult {
    pub group_id: String,
    pub selected_suite_key: Option<String>,
    pub job_id: Option<String>,
    pub enabled_suite_keys: Vec<String>,
    pub disabled_suite_keys: Vec<String>,
    /// 本次互斥切换同步 looks.json 时清理掉的失效 NPC 外观选择
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npc_look_cleaned_choices: Vec<NpcLookCleanedChoice>,
    /// V1.5 F1：互斥切换（dry_run 预览）将被停用的模组里会往存档里加东西的清单
    #[serde(default)]
    pub save_content_risks: Vec<SaveContentRiskItem>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuggestExclusiveRequest {
    pub preset_kind: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExclusiveCandidate {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub reason: String,
    pub confidence: f64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreatePlaythroughRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub color: Option<String>,
    pub bound_save_folder: Option<String>,
    pub clone_from_profile_id: Option<String>,
    pub exclusive_selections: std::collections::HashMap<String, Option<String>>,
    #[serde(default = "default_true")]
    pub activate_now: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaythroughCreateResult {
    pub profile: ModProfile,
    pub switch_report: Option<ProfileSwitchReport>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuiteKeysPayload {
    pub suite_keys: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SetSuiteAvatarRequest {
    pub suite_key: String,
    pub source_path: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AvatarResult {
    pub suite_key: String,
    pub data_url: Option<String>,
    pub source: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncThumbnailsRequest {
    pub suite_keys: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub download_local_cache: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncThumbnailsResult {
    pub job_id: String,
    pub fetched_urls: u64,
    pub downloaded_files: u64,
    pub failed: u64,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfigFieldItem {
    pub key: String,
    pub value: serde_json::Value,
    pub value_type: String,
    pub label_zh: Option<String>,
    pub desc_zh: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModConfigFile {
    pub unique_id: String,
    pub component_name: String,
    pub rel_path: String,
    pub config_path: String,
    pub exists: bool,
    pub has_backup: bool,
    pub raw_json: String,
    pub fields: Vec<ConfigFieldItem>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuiteConfigsResponse {
    pub suite_key: String,
    pub display_name: String,
    pub configs: Vec<ModConfigFile>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveModConfigRequest {
    pub unique_id: String,
    pub entries: Option<std::collections::HashMap<String, serde_json::Value>>,
    pub raw_json: Option<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UniqueIdPayload {
    pub unique_id: String,
}

// J. 本地素材预览与互斥风格比较

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewAssetsRequest {
    pub suite_key: String,
    pub max_items: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewAssetGroup {
    pub name: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewAssetItem {
    pub asset_id: String,
    pub rel_path: String,
    pub label: String,
    pub group: String,
    pub width: u32,
    pub height: u32,
    pub is_portrait_sheet: bool,
    pub is_pixel_art: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuitePreviewResponse {
    pub suite_key: String,
    pub display_name: String,
    pub preview_kind: String,
    pub cover_url: Option<String>,
    pub local_cover_data_url: Option<String>,
    pub total_png_count: u64,
    pub groups: Vec<PreviewAssetGroup>,
    pub items: Vec<PreviewAssetItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadPreviewImagesRequest {
    pub suite_key: String,
    pub asset_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareSampleTile {
    pub subject: String,
    pub asset_id: String,
    pub data_url: String,
    pub width: u32,
    pub height: u32,
    pub is_portrait_sheet: bool,
    pub is_pixel_art: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExclusiveCompareMember {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub enabled: bool,
    pub cover_url: Option<String>,
    pub local_cover_data_url: Option<String>,
    pub total_png_count: u64,
    pub samples: Vec<CompareSampleTile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExclusiveComparisonResponse {
    pub group_id: String,
    pub group_name: String,
    pub compare_mode: String,
    pub shared_subjects: Vec<String>,
    pub members: Vec<ExclusiveCompareMember>,
}

// K. 新手指南、个人笔记与全局快捷键

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteGuideRequest {
    pub suite_key: String,
    #[serde(default)]
    pub fetch_remote_summary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModHotkeyItem {
    pub unique_id: String,
    pub component_name: String,
    pub config_key: String,
    pub binding: String,
    pub normalized_binding: String,
    pub label_zh: Option<String>,
    pub is_unbound: bool,
    pub conflict_with: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteGuideResponse {
    #[serde(default)]
    pub summary_zh: Option<String>,
    #[serde(default)]
    pub summary_zh_source: Option<String>,

    pub suite_key: String,
    pub display_name: String,
    pub author: String,
    pub installed_version: String,
    pub manifest_description: String,
    pub nexus_summary: Option<String>,
    pub readme_filename: Option<String>,
    pub readme_excerpt: Option<String>,
    pub user_note: String,
    pub beginner_tips: Vec<String>,
    pub hotkeys: Vec<ModHotkeyItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSuiteNoteRequest {
    pub suite_key: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalHotkeyEntry {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub enabled: bool,
    pub unique_id: String,
    pub component_name: String,
    pub config_key: String,
    pub binding: String,
    pub normalized_binding: String,
    pub label_zh: Option<String>,
    pub has_conflict: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConflictGroup {
    pub normalized_binding: String,
    pub display_binding: String,
    pub entries: Vec<GlobalHotkeyEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalHotkeysResponse {
    pub total_hotkeys: u64,
    pub enabled_hotkeys: u64,
    pub conflict_count: u64,
    pub items: Vec<GlobalHotkeyEntry>,
    pub conflicts: Vec<HotkeyConflictGroup>,
}

// L. Nexus 在线搜索、本体及汉化组合安装

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusSearchRequest {
    pub query: String,
    pub sort: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusSearchResultItem {
    pub mod_id: String,
    pub name: String,
    pub summary: String,
    pub version: Option<String>,
    pub author: String,
    pub endorsements: i64,
    pub downloads: i64,
    pub updated_at: Option<String>,
    pub thumbnail_url: Option<String>,
    pub picture_url: Option<String>,
    pub url: String,
    pub installed_suite_key: Option<String>,
    pub installed_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusSearchResponse {
    pub query: String,
    pub is_id_lookup: bool,
    pub total_count: u64,
    pub page: u64,
    pub page_size: u64,
    pub items: Vec<NexusSearchResultItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusModIdPayload {
    pub mod_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusFileOption {
    pub file_id: i64,
    pub name: String,
    pub version: Option<String>,
    pub category: String,
    pub size_kb: Option<u64>,
    pub uploaded_at: Option<String>,
    pub direct_file_url: String,
    pub is_recommended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusTranslationOption {
    pub mod_id: String,
    pub name: String,
    pub version: Option<String>,
    pub author: String,
    pub summary: String,
    pub endorsements: i64,
    pub updated_at: Option<String>,
    pub url: String,
    pub match_reason: String,
    pub confidence: f64,
    pub recommended_file_id: Option<i64>,
    pub recommended_file_name: Option<String>,
    pub direct_file_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusModBundleResponse {
    pub mod_info: NexusSearchResultItem,
    pub files: Vec<NexusFileOption>,
    pub recommended_file_id: Option<i64>,
    pub chinese_translations: Vec<NexusTranslationOption>,
    pub nexus_account_mode: String,
    pub nxm_registered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallNexusBundleRequest {
    pub base_mod_id: String,
    pub base_file_id: i64,
    pub base_name: String,
    pub translation_mod_id: Option<String>,
    pub translation_file_id: Option<i64>,
    pub translation_name: Option<String>,
    pub translation_kind: Option<String>,
    pub target_category: String,
    #[serde(default = "default_true")]
    pub auto_install: bool,
    #[serde(default = "default_true")]
    pub auto_save_pairing: bool,
    pub i18n_strategy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallNexusBundleResponse {
    pub mode: String,
    pub message: String,
    pub staged_items: Vec<StagingItem>,
    pub install_report: Option<InstallJobReport>,
    pub pairing_saved: bool,
    pub nxm_urls_to_open: Vec<String>,
}

// ── M. V1.2 简介同步、翻译与版本日志 ──
fn default_auto_engine() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSummariesRequest {
    pub suite_keys: Option<Vec<String>>,
    #[serde(default)]
    pub force: bool,
    #[serde(default = "default_true")]
    pub include_thumbnails: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSummariesResult {
    pub job_id: String,
    pub total_targets: u64,
    pub fetched_count: u64,
    pub skipped_cached: u64,
    pub failed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateSummariesRequest {
    pub suite_keys: Option<Vec<String>>,
    #[serde(default = "default_auto_engine")]
    pub engine: String,
    #[serde(default)]
    pub force: bool,
    pub limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateSummariesResult {
    pub job_id: String,
    pub engine_used: String,
    pub translated_count: u64,
    pub skipped_already_cn: u64,
    pub remaining_untranslated: u64,
    pub failed: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSuiteSummaryZhRequest {
    pub suite_key: String,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangelogVersionBlock {
    pub version: String,
    pub uploaded_at: Option<String>,
    pub bullets: Vec<String>,
    pub raw_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchChangelogRequest {
    pub suite_key: String,
    #[serde(default)]
    pub force_refresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteChangelogResponse {
    pub suite_key: String,
    pub display_name: String,
    pub installed_version: String,
    pub latest_version: Option<String>,
    pub source: Option<String>,
    pub entries: Vec<ChangelogVersionBlock>,
    pub summary_zh: Option<String>,
    pub fetched_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslateChangelogRequest {
    pub suite_key: String,
    #[serde(default = "default_auto_engine")]
    pub engine: String,
    #[serde(default)]
    pub force: bool,
}

impl Default for SyncSummariesRequest {
    fn default() -> Self {
        Self {
            suite_keys: None,
            force: false,
            include_thumbnails: true,
        }
    }
}
impl Default for TranslateSummariesRequest {
    fn default() -> Self {
        Self {
            suite_keys: None,
            engine: default_auto_engine(),
            force: false,
            limit: None,
        }
    }
}

// ── N. V1.3 SMAPI 官方兼容状态、缺前置一键装 ──

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompatLink {
    pub label: String,
    pub url: String,
    /// `unofficial` 非官方修复版 / `alternative` 替代模组 / `page` 其他页面
    pub kind: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmapiCompat {
    /// ok / optional / workaround / unofficial / broken / abandoned / obsolete / unknown
    pub status: String,
    pub summary: Option<String>,
    pub summary_zh: Option<String>,
    pub explain_zh: String,
    pub broke_in: Option<String>,
    pub links: Vec<CompatLink>,
    pub unofficial_version: Option<String>,
    pub unofficial_url: Option<String>,
    pub suggested_is_unofficial: bool,
    pub has_unofficial_update: bool,
    pub is_problem: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslateCompatRequest {
    pub suite_keys: Option<Vec<String>>,
    #[serde(default = "default_auto_engine")]
    pub engine: String,
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslateCompatResult {
    pub engine_used: String,
    pub translated_count: u64,
    pub cached_count: u64,
    pub failed: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MissingDepItem {
    /// 去重键：UniqueID（小写）或 `nexus:<id>`
    pub key: String,
    pub unique_id: Option<String>,
    pub name: String,
    /// `missing` 未安装 / `outdated` 版本过低 / `transitive` 前置的前置
    pub reason: String,
    pub required_by: Vec<String>,
    pub required_by_keys: Vec<String>,
    pub minimum_version: Option<String>,
    pub installed_version: Option<String>,
    pub installed_suite_key: Option<String>,
    pub depth: u64,
    pub found: bool,
    pub not_found_reason: Option<String>,
    /// `nexus` / `github` / `other`
    pub source: Option<String>,
    pub nexus_mod_id: Option<String>,
    pub file_id: Option<i64>,
    pub file_name: Option<String>,
    pub github_repo: Option<String>,
    pub page_url: Option<String>,
    pub direct_file_url: Option<String>,
    pub latest_version: Option<String>,
    pub compat_status: String,
    pub can_auto_install: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MissingDepsResponse {
    pub items: Vec<MissingDepItem>,
    pub total: u64,
    pub installable: u64,
    pub not_found: u64,
    pub nexus_account_mode: String,
    pub nxm_registered: bool,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MissingDepTarget {
    pub key: String,
    pub name: String,
    pub nexus_mod_id: Option<String>,
    pub file_id: Option<i64>,
    pub github_repo: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallMissingDepsRequest {
    pub items: Vec<MissingDepTarget>,
    pub target_category: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MissingDepInstallResult {
    pub key: String,
    pub name: String,
    /// `installed` / `open_page` / `failed`
    pub status: String,
    pub message: String,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallMissingDepsResponse {
    /// `premium_auto` / `free_nxm_guided` / `mixed`
    pub mode: String,
    pub installed_count: u64,
    pub failed_count: u64,
    pub results: Vec<MissingDepInstallResult>,
    pub pages_to_open: Vec<MissingDepInstallResult>,
    /// V1.4（M8）：这一批装成的事务。正常只有一个（整批一起装）；整批组装失败退回逐项装时有多个。
    /// 用 `rollback_jobs` 可以把这一批前置一起撤掉。
    #[serde(default)]
    pub job_ids: Vec<String>,
    /// 整批只有一个事务时就是它
    #[serde(default)]
    pub job_id: Option<String>,
}

// ── N. 更新流修复、多目标汉化合集、词条措辞采用与批量一键更新 ─────────────

fn default_idle() -> String {
    "idle".to_string()
}

/// 多目标汉化合集包中的单个子目录匹配结果
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StagingSubTarget {
    /// 子目标唯一标识（相对目录或清单路径）
    pub sub_id: String,
    /// 压缩包内相对路径（如 `[CP] H&W Bakery Furniture/i18n/zh.json`）
    pub source_rel: String,
    /// 面向玩家的子目录展示名
    pub label: String,
    /// 类型：`overlay_zh` | `standalone_mod`
    pub kind: String,
    /// 匹配到的本地套件键
    pub matched_suite_key: Option<String>,
    /// 匹配到的本地套件显示名
    pub matched_suite_name: Option<String>,
    /// 目标组件相对 Mods/ 的路径
    pub target_rel_path: Option<String>,
    /// 匹配状态：`matched` | `skipped_not_installed` | `skipped_other_pairing` | `skipped_identical` | `ambiguous` | `skipped_by_user`（拿不准的子项被玩家选择不装）
    pub match_status: String,
    /// 是否默认勾选安装
    pub selected: bool,
    /// 词条差异简述
    pub diff_summary: Option<String>,
    /// 新增词条数
    #[serde(default)]
    pub added_keys: u64,
    /// 同键但译文措辞不同的条数
    #[serde(default)]
    pub wording_diff_keys: u64,
    /// 本地已有但新包没有的词条数
    #[serde(default)]
    pub local_extra_keys: u64,
    /// 跳过或需人工确认的中文说明
    pub note: Option<String>,
}

/// `merge_missing` 保留本地旧中文时，新版有不同措辞但未采用的明细项
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct I18nWordingDiffItem {
    pub suite_key: Option<String>,
    pub suite_name: Option<String>,
    pub unique_id: String,
    pub rel_path: String,
    pub file: String,
    pub key: String,
    pub en_value: Option<String>,
    pub kept_zh: String,
    pub new_zh: String,
}

/// 单条新版措辞采用条目
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AdoptWordingEntry {
    pub unique_id: String,
    pub file: String,
    pub key: String,
    pub new_zh: String,
}

/// 按条或按安装任务整体采用新版措辞请求
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AdoptI18nWordingRequest {
    /// 按安装任务 ID 整体采用（可选配合 unique_id / keys 过滤）
    pub job_id: Option<String>,
    /// 仅采用指定组件的词条（配合 job_id 使用）
    pub unique_id: Option<String>,
    /// 仅采用指定键名的词条（配合 job_id 使用）
    pub keys: Option<Vec<String>>,
    /// 显式按条传入要采用的新版措辞（非空时优先使用）
    #[serde(default)]
    pub entries: Vec<AdoptWordingEntry>,
}

/// 采用新版措辞响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AdoptI18nWordingResult {
    pub job_id: String,
    pub adopted_count: u64,
    pub affected_files: Vec<String>,
    pub message: String,
}

/// 不安装暂存包、只把对应来源关联的汉化配对标为最新
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MarkStagingPairingsRequest {
    pub stage_id: String,
    /// 标记完成后是否同时移除该暂存项（默认 true）
    #[serde(default = "default_true")]
    pub remove_stage: bool,
}

/// 标记暂存配对为最新响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MarkStagingPairingsResult {
    pub stage_id: String,
    pub updated_count: u64,
    pub updated_suite_keys: Vec<String>,
    pub removed_stage: bool,
    pub message: String,
}

/// 一键下载并自动安装确定项请求
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyUpdatesBatchRequest {
    /// 可选限定只处理指定套件；为空表示全部未暂缓可更新项
    pub suite_keys: Option<Vec<String>>,
    /// 仅下载到待安装，不自动安装（默认 false）
    #[serde(default)]
    pub download_only: bool,
    /// 覆盖默认汉化合并策略（留空沿用设置）
    pub i18n_strategy: Option<String>,
}

/// 一键更新中留在待确认或需要人工处理的单条说明
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PendingReviewSummary {
    pub stage_id: Option<String>,
    pub suite_key: Option<String>,
    pub display_name: String,
    /// `needs_review` | `direct_cn_warning` | `sub_target_conflict` | `manual_file_selection` | `game_running` | `free_account_manual` | `download_error`
    pub reason_code: String,
    pub reason: String,
    pub url: Option<String>,
}

/// 一键下载并更新响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyUpdatesBatchResponse {
    pub batch_id: String,
    pub summary: String,
    pub game_running_download_only: bool,
    pub downloaded_count: u64,
    pub skipped_already_installed: u64,
    pub download_failed_count: u64,
    pub auto_installed_count: u64,
    pub install_job_id: Option<String>,
    /// 整批组装失败退回逐项安装时，每个成功项各自的事务 ID（正常情况下只有一个）
    #[serde(default)]
    pub install_job_ids: Vec<String>,
    pub install_report: Option<InstallJobReport>,
    pub pending_items: Vec<PendingReviewSummary>,
    pub pending_stages: Vec<StagingItem>,
    pub errors: Vec<String>,
    pub overview: OverviewResponse,
}

/// 免费账号记录/清除队列行下载等待状态请求
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueueDownloadTrackRequest {
    pub source_type: String,
    pub source_id: String,
    pub file_id: Option<i64>,
    pub suite_key: Option<String>,
    /// `waiting_browser`（默认）或 `idle`（清除标记）
    pub status: Option<String>,
}

// ── P. V1.3 NPC 图鉴与美化改动透视 ──

/// NPC 头像引用：优先当前推测生效的立绘模组（通过 read_preview_images 按需读取），
/// 无立绘模组的原版角色回落为纯 Rust 解码原版 Content/Portraits/*.xnb 得到的 PNG Data URL。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcAvatarRef {
    /// "mod" | "vanilla"
    pub source: String,
    /// source == "mod" 时所属模组套件 key（供 read_preview_images 使用）
    pub suite_key: Option<String>,
    /// source == "mod" 时所属模组显示名
    pub suite_name: Option<String>,
    /// source == "mod" 时相对于 Mods/ 的安全资源 ID（供 read_preview_images 使用）
    pub asset_id: Option<String>,
    /// source == "vanilla"（或开发 Mock）时直接内联的 PNG/SVG Data URL
    pub data_url: Option<String>,
    pub width: u32,
    pub height: u32,
    /// 是否为 2 列 × N 行立绘表情表（前端可用 PortraitCrop 左上角 1:1 裁出默认表情）
    pub is_portrait_sheet: bool,
    pub is_pixel_art: bool,
}

/// 单个 NPC 在 7 类改动上的模组数量统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcEditCounts {
    /// 立绘（Portraits/*、Portraiture、HD Portraits）
    pub portrait: u64,
    /// 外观行走图（Characters/*）
    pub appearance: u64,
    /// 对话（Characters/Dialogue/*、MarriageDialogue* 等）
    pub dialogue: u64,
    /// 日程（Characters/schedules/*）
    pub schedule: u64,
    /// 角色数据（Data/Characters、Data/NPCDispositions）
    pub character_data: u64,
    /// 礼物喜好（Data/NPCGiftTastes）
    pub gift_tastes: u64,
    /// 事件脚本提及（Data/Events/*，粗略匹配）
    pub events: u64,
}

/// list_npcs 返回的单个 NPC 卡片摘要
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcSummaryCard {
    /// 规范化内部角色 ID（用于 get_npc_detail 查询，如 "Abigail"、"Sophia"、"AminaSBV"）
    pub id: String,
    /// 主显示名（优先中文名，无中文则回落英文显示名）
    pub display_name: String,
    /// 英文显示名（如 "Abigail"、"Professor Snail"、"Sophia"）
    pub name_en: String,
    /// 中文显示名（如 "阿比盖尔"、"索菲亚"，无汉化时为 None）
    pub name_zh: Option<String>,
    /// 来源类型："vanilla" | "mod"
    pub source: String,
    /// 模组新增角色的来源套件 key（原版为 None）
    pub source_suite_key: Option<String>,
    /// 模组新增角色的来源模组名称（原版为 None）
    pub source_suite_name: Option<String>,
    /// 来源本身是否处于启用态（原版恒为 true；仅由已停用模组新增的角色为 false）
    pub source_enabled: bool,
    /// 是否可送礼（原版不可送礼配角或 Data/Characters 标记不可社交/送礼的角色为 false）
    pub can_receive_gifts: bool,
    /// 卡片头像引用（优先当前生效立绘模组，其次原版 XNB 解码，否则 None）
    pub avatar: Option<NpcAvatarRef>,
    /// 已启用模组在各类别上的改动数
    pub counts: NpcEditCounts,
    /// 已停用模组在各类别上的改动数
    pub disabled_counts: NpcEditCounts,
    /// 是否存在资源冲突（同一资源被多个已启用模组同时 Load）
    pub has_conflict: bool,
    /// 影响该 NPC 的已启用模组（Suite）总数
    pub enabled_mod_count: u64,
    /// 影响该 NPC 的已停用模组（Suite）总数
    pub disabled_mod_count: u64,
    /// 剧情 / 幕后角色（图鉴默认不显示，也不计入总人数和「模组新增」）：
    /// `story_actor` = 只有立绘 / 行走图贴图，没有角色数据、日程、对话、礼物喜好；
    /// `hidden_npc` = 有角色数据但不可社交、没有礼物喜好、显示名是占位。普通角色为 None
    #[serde(default)]
    pub backstage_kind: Option<String>,
}

/// list_npcs 顶层响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcListResponse {
    /// 全部识别到的 NPC 卡片列表
    pub items: Vec<NpcSummaryCard>,
    /// 当前启用模组组下的有效 NPC 总数（原版 + 已启用模组新增）
    pub total_active_npcs: u64,
    /// 原版 NPC 数量
    pub vanilla_count: u64,
    /// 模组新增 NPC 数量（已启用来源）
    pub custom_active_count: u64,
    /// 仅存在于已停用模组中的新增 NPC 数量
    pub custom_disabled_count: u64,
    /// 存在 Load 冲突的 NPC 数量
    pub conflict_npc_count: u64,
    /// 剧情 / 幕后角色数量（`backstage_kind` 非空；已从上面各项计数里排除）
    #[serde(default)]
    pub backstage_count: u64,
    /// 本次构建或命中缓存的耗时（毫秒）
    pub scan_ms: u64,
    /// 是否命中扫描指纹缓存
    pub from_cache: bool,
}

/// get_npc_detail 请求参数
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcDetailRequest {
    pub npc_id: String,
}

/// 某个类别下单个模组对该 NPC 的改动条目
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcModEditItem {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    /// 触及此 NPC 的组件是否处于启用状态
    pub enabled: bool,
    /// 是否为新增该 NPC 的本体模组
    pub is_source_mod: bool,
    /// 改动方式摘要（如 ["EditImage"]、["Load"]、["Portraiture"]、["HDPortraits"]）
    pub actions: Vec<String>,
    /// 命中的具体资源目标列表（如 ["Portraits/Abigail", "Portraits/Abigail_Beach"]）
    pub targets: Vec<String>,
    /// 中文改动说明
    pub summary: String,
    /// Content Patcher Priority 标签（如 "Default"、"High"、"Low"、"Portraiture"）
    pub priority: String,
    /// 是否带 When 条件或含动态未完全展开 token（标“按条件生效”）
    pub is_conditional: bool,
    /// 条件简要说明（无则为 None）
    pub condition_note: Option<String>,
    /// 是否与其他已启用模组在同一目标上重复 Load 产生冲突
    pub has_conflict: bool,
    /// 产生 Load 冲突的具体目标资源列表
    pub conflict_targets: Vec<String>,
    /// 在立绘/外观类别中，按框架优先级、CP Priority 与加载顺序推测为当前最终生效的那一个
    pub is_effective_winner: bool,
    /// 是否为尽力而为的粗略匹配（如 Data/Events/* 事件脚本提及）
    pub is_rough: bool,
    /// 美化预览图片引用列表（配合 suite_key 直接调用 read_preview_images）
    pub preview_assets: Vec<PreviewAssetItem>,
}

/// 按类别分组的改动区块
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcEditCategoryGroup {
    /// 类别键："portrait" | "appearance" | "dialogue" | "schedule" | "character_data" | "gift_tastes" | "events"
    pub kind: String,
    /// 类别中文标题
    pub label_zh: String,
    /// 该类别是否为粗略匹配（events 为 true）
    pub is_rough: bool,
    /// 该类别下是否存在 Load 冲突
    pub has_conflict: bool,
    /// 推测当前最终生效的模组 suite_key（针对立绘与外观类别）
    pub effective_suite_key: Option<String>,
    /// 已启用模组数
    pub enabled_count: u64,
    /// 已停用模组数
    pub disabled_count: u64,
    /// 涉及的模组列表（已启用排前，推测生效与冲突项优先，停用项排后）
    pub items: Vec<NpcModEditItem>,
}

/// get_npc_detail 返回的单个 NPC 完整详情
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcDetailResponse {
    /// 角色卡片基础摘要
    pub npc: NpcSummaryCard,
    /// 原版默认立绘 Data URL（仅原版角色且成功从 Content/Portraits/*.xnb 解码时提供）
    pub vanilla_portrait_data_url: Option<String>,
    pub vanilla_portrait_width: u32,
    pub vanilla_portrait_height: u32,
    pub vanilla_is_portrait_sheet: bool,
    /// 按 7 大类别分组的改动详情列表
    pub groups: Vec<NpcEditCategoryGroup>,
}

// ── V1.4 闪退二分排查 ─────────────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectPreviewRequest {
    /// 「最近 N 天新装或更新的」里的 N，默认 7
    #[serde(default)]
    pub recent_days: Option<u32>,
}

/// 开始排查前的预览：范围大小、预计轮数
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectPreview {
    /// 全部启用的模组（按套件计，不含 SMAPI 自带组件）
    pub all_count: u64,
    /// 最近 N 天新装或更新的（有管家安装记录的）
    pub recent_count: u64,
    pub recent_days: u32,
    pub recent_names: Vec<String>,
    /// `recent`（有记录时）/ `all`
    pub default_scope: String,
    pub estimated_rounds_all: u32,
    pub max_rounds_all: u32,
    pub estimated_rounds_recent: u32,
    pub max_rounds_recent: u32,
    /// 会自动备份的存档数
    pub saves_count: u64,
    /// 不参与排查的 SMAPI 自带组件
    pub builtin_names: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectStartRequest {
    /// `launch_crash` 启动就闪退 / `save_crash` 进存档后闪退或报错 / `other` 其他
    pub symptom: String,
    /// `all` / `recent`
    pub scope: String,
    #[serde(default)]
    pub recent_days: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectAnswerRequest {
    /// `bad` 还出问题 / `good` 正常 / `skip` 说不准，这轮不算 / `reapply` 重新应用这一轮的启用状态
    pub answer: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectFinishRequest {
    /// `restore` 恢复原样 / `keep_suspects_disabled` 恢复但嫌疑模组保持停用
    pub mode: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectUnitView {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub component_count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectRoundView {
    pub number: u32,
    /// `first_half` / `second_half` / `confirm`
    pub kind: String,
    pub testing_count: u64,
    /// `bad` / `good` / `skip`
    pub answer: String,
    /// 这一轮游戏退出时管家的判断：`normal` / `crash` / `uncertain`
    pub verdict_kind: Option<String>,
    pub verdict_title: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectSaveBackup {
    pub save_folder: String,
    pub farm_name: String,
    pub backup_id: String,
}

/// 进行中（或已出结果、等玩家选择怎么收尾）的排查
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectState {
    pub session_id: String,
    pub started_at: String,
    pub symptom: String,
    pub scope: String,
    pub recent_days: Option<u32>,
    /// `testing` 进行中 / `found` 找到了 / `conflict` 两半都正常 / `not_in_scope` 范围里找不到
    pub status: String,
    /// 第几轮（从 1 开始）
    pub round_number: u32,
    /// 本轮类型：`first_half` / `second_half` / `confirm`；出结果后为空
    pub round_kind: Option<String>,
    /// 本轮开着的嫌疑模组
    pub testing: Vec<BisectUnitView>,
    /// 本轮暂时停掉的嫌疑模组
    pub paused: Vec<BisectUnitView>,
    /// 因为依赖关系跟着停掉的其他模组数
    pub cascade_off_count: u64,
    pub candidate_count: u64,
    pub total_units: u64,
    pub remaining_rounds_min: u32,
    pub remaining_rounds_max: u32,
    pub history: Vec<BisectRoundView>,
    /// `found` 时的嫌疑模组
    pub suspects: Vec<BisectUnitView>,
    /// `conflict` 时最可疑的两组
    pub conflict_a: Vec<BisectUnitView>,
    pub conflict_b: Vec<BisectUnitView>,
    pub save_backups: Vec<BisectSaveBackup>,
    /// 排查期间被改过的存档文件夹
    pub saves_changed: Vec<String>,
    /// 本轮启动游戏后的退出判断（还没启动过为空）
    pub last_exit: Option<GameExitVerdict>,
    /// 模组目录的启用状态和本轮应有的不一致（比如管家在切换途中被关掉），可以点「重新应用」
    pub state_mismatch: bool,
    /// 没能切换的组件（被移动或删除了）
    pub skipped_paths: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectSuspect {
    pub unit: BisectUnitView,
    pub installed_version: String,
    pub has_update: bool,
    pub latest_version: Option<String>,
    pub base_url: Option<String>,
    /// smapi.io 兼容状态（ok / broken / unofficial …）
    pub compat_status: String,
    pub compat_explain_zh: String,
    pub unofficial_url: Option<String>,
    pub unofficial_version: Option<String>,
    /// 日志里提到它的几行
    pub log_lines: Vec<String>,
}

/// 结果页
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectReport {
    pub status: String,
    pub rounds_used: u32,
    pub suspects: Vec<BisectSuspect>,
    pub conflict_a: Vec<BisectUnitView>,
    pub conflict_b: Vec<BisectUnitView>,
    /// 出问题那一轮日志里最后几条报错
    pub log_excerpt: Vec<String>,
    /// 能对上的日志医生规则
    pub issues: Vec<SmapiLogIssue>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BisectFinishResult {
    pub restored_count: u64,
    /// 保持停用的模组（嫌疑模组 + 依赖它们的）
    pub kept_disabled: Vec<BisectUnitView>,
    /// 没能恢复的组件（被移动或删除了）
    pub skipped_paths: Vec<String>,
    pub job_id: Option<String>,
}

// ── Q. NPC 外观选择（内置 SMAPI 模组联动） ────────────────────────────────

/// 同步 looks.json 时从 choices.json 清理掉的单条失效选择记录
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcLookCleanedChoice {
    pub npc_id: String,
    pub display_name: String,
    /// `"portrait"` | `"sprite"` | `"hd"`
    pub kind: String,
    pub removed_option_id: String,
    pub reason: String,
}

/// 内置 NPC 外观选择模组的安装与生成状态
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookStatus {
    pub installed: bool,
    pub enabled: bool,
    pub installed_version: Option<String>,
    pub bundled_version: String,
    pub update_available: bool,
    pub rel_path: Option<String>,
    pub looks_generated_at: Option<String>,
    pub looks_exists: bool,
    pub switchable_npc_count: u64,
    pub customized_npc_count: u64,
    #[serde(default)]
    pub cleaned_choices: Vec<NpcLookCleanedChoice>,
}

/// 安装、启用、更新或停用内置外观选择模组的结果
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookModActionResult {
    pub job_id: Option<String>,
    /// `"installed"` | `"enabled"` | `"updated"` | `"updated_and_enabled"` | `"repaired"` | `"repaired_and_enabled"` | `"already_ready"` | `"disabled"` | `"already_disabled"` | `"not_installed"`
    pub action: String,
    pub message: String,
    pub status: NpcLookStatus,
    #[serde(default)]
    pub cleaned_choices: Vec<NpcLookCleanedChoice>,
}

/// 按套（立绘与行走图 options 按 id 取并集）合并后的候选套摘要
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcLookSetSummary {
    /// 稳定 id：套件 suite_key，原版为 `"vanilla"`
    pub id: String,
    pub name: String,
    pub has_portrait: bool,
    pub has_sprite: bool,
}

/// 单个可切换外观 NPC 的汇总条目（供图鉴卡片角标与筛选使用）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookNpcSummary {
    pub npc_id: String,
    pub display_name: String,
    pub portraiture_managed: bool,
    pub portrait_option_count: u64,
    pub sprite_option_count: u64,
    /// V1.5：实际可用的 Portraiture 高清文件夹数（不含固定项 `"vanilla"`）
    #[serde(default)]
    pub hd_option_count: u64,
    pub portrait_default_option_id: Option<String>,
    pub sprite_default_option_id: Option<String>,
    /// `None` 表示默认
    pub selected_portrait_id: Option<String>,
    /// `None` 表示默认
    pub selected_sprite_id: Option<String>,
    /// V1.5：`None` 表示跟随 Portraiture，`Some("vanilla")` 表示不用高清，`Some(folder)` 表示指定文件夹
    #[serde(default)]
    pub selected_hd_id: Option<String>,
    pub has_custom_choice: bool,
    pub has_partial_option: bool,
    pub sets: Vec<NpcLookSetSummary>,
}

/// 全库可用的单个 Portraiture 高清文件夹汇总（供工具栏「全员高清换成…」使用）
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcLookHdFolderSummary {
    /// 与 `choices.json` `hd` 取值一致（文件夹名）
    pub id: String,
    /// 传给 Portraiture `setPreset` 的文件夹名
    pub folder: String,
    /// 面向玩家展示的名称
    pub name: String,
    /// `"direct_folder"` | `"content_pack"` | `"hdp_aggregate"` | `"hdp_sideload"`
    pub source_kind: String,
    #[serde(default)]
    pub source_unique_id: Option<String>,
    #[serde(default)]
    pub suite_key: Option<String>,
    /// 该文件夹覆盖的角色数量
    pub npc_count: u64,
}

/// get_npc_look_summary 顶层响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookSummaryResponse {
    pub status: NpcLookStatus,
    pub switchable_npc_count: u64,
    pub portrait_switchable_count: u64,
    pub sprite_switchable_count: u64,
    /// V1.5：拥有至少 1 个实际 Portraiture 高清文件夹的角色数
    #[serde(default)]
    pub hd_switchable_count: u64,
    pub customized_npc_count: u64,
    /// V1.5：本机是否已安装 Portraiture 本体
    #[serde(default)]
    pub portraiture_installed: bool,
    /// V1.5：Portraiture 本体是否已启用
    #[serde(default)]
    pub portraiture_enabled: bool,
    /// V1.5：PortraiturePlus 是否已启用
    #[serde(default)]
    pub portraiture_plus_enabled: bool,
    /// V1.5：Portraiture 当前全局 `active` 文件夹名
    #[serde(default)]
    pub portraiture_active_folder: Option<String>,
    /// V1.5：全库可用的高清文件夹汇总列表
    #[serde(default)]
    pub hd_folders: Vec<NpcLookHdFolderSummary>,
    pub items: Vec<NpcLookNpcSummary>,
}

/// 单个外观候选项的前端展示模型（含缩略图、partial 说明与当前选中态）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookOptionView {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_selected: bool,
    pub partial: bool,
    pub notes: Vec<String>,
    pub variant_count: u64,
    pub variant_labels: Vec<String>,
    /// 复用 NpcAvatarRef：模组选项走 suite_key + asset_id（配合 read_preview_images），原版或无对应组件路径时提供内联 data_url
    pub preview: Option<NpcAvatarRef>,
}

/// 立绘或行走图单个槽位的候选列表与当前选择
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookSlotCandidates {
    pub default_option_id: Option<String>,
    /// `None` 表示当前选「默认」
    pub selected_option_id: Option<String>,
    pub options: Vec<NpcLookOptionView>,
}

/// V1.5：单个 Portraiture 高清立绘候选项的前端展示模型
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookHdOptionView {
    /// 写入 `choices.json` `hd` 字段的值：`"vanilla"` 或 Portraiture 文件夹名
    pub id: String,
    /// 传给 Portraiture `setPreset` 的运行时文件夹名（不用高清固定为 `"Vanilla"`）
    pub folder: String,
    /// 面向玩家展示的名称
    pub name: String,
    /// `"vanilla"` | `"direct_folder"` | `"content_pack"` | `"hdp_aggregate"` | `"hdp_sideload"`
    pub source_kind: String,
    /// 内容包或侧载包的组件 UniqueID（直放文件夹与固定项为 `None`）
    #[serde(default)]
    pub source_unique_id: Option<String>,
    /// 关联的模组套件 key（供预览链路与同套件识别使用）
    #[serde(default)]
    pub suite_key: Option<String>,
    /// 当前是否处于显式选中态
    pub is_selected: bool,
    /// 是否包含需要启用 PortraiturePlus 才按条件生效的变体文件
    #[serde(default)]
    pub requires_portraiture_plus: bool,
    /// 面向玩家的中文补充说明
    #[serde(default)]
    pub notes: Vec<String>,
    /// 变体数量
    pub variant_count: u64,
    /// 季节/地点/节日等变体中文标签列表
    #[serde(default)]
    pub variant_labels: Vec<String>,
    /// 单格边长像素（`max(width / 2, 64)`，如 512 宽高清立绘为 256）
    #[serde(default)]
    pub tile_size: Option<u32>,
    /// 缩略图引用（复用 `NpcAvatarRef` 与 `read_preview_images` 预览链路）
    #[serde(default)]
    pub preview: Option<NpcAvatarRef>,
}

/// V1.5：扫描发现但 Portraiture 无法读取或会导致异常的高清立绘文件警告
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcLookHdWarning {
    pub rel_path: String,
    pub reason: String,
}

/// V1.5：单个 NPC 的 Portraiture 高清立绘槽位候选与当前选择
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookHdSlotCandidates {
    /// `None` 表示跟随 Portraiture，`Some("vanilla")` 表示不用高清，`Some(folder)` 表示指定文件夹
    #[serde(default)]
    pub selected_option_id: Option<String>,
    /// 高清候选项列表（有可用文件夹时第 1 项固定为 `"vanilla"`）
    #[serde(default)]
    pub options: Vec<NpcLookHdOptionView>,
    /// 不可读或异常文件警告列表
    #[serde(default)]
    pub warnings: Vec<NpcLookHdWarning>,
}

/// get_npc_look_candidates 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NpcLookCandidatesResponse {
    pub npc_id: String,
    pub display_name: String,
    pub portraiture_managed: bool,
    pub mod_installed: bool,
    pub mod_enabled: bool,
    /// V1.5：本机是否已安装 Portraiture 本体
    #[serde(default)]
    pub portraiture_installed: bool,
    /// V1.5：Portraiture 本体当前是否已启用
    #[serde(default)]
    pub portraiture_enabled: bool,
    /// V1.5：PortraiturePlus 当前是否已启用
    #[serde(default)]
    pub portraiture_plus_enabled: bool,
    /// V1.5：Portraiture 当前全局 `active` 文件夹名
    #[serde(default)]
    pub portraiture_active_folder: Option<String>,
    pub portrait: NpcLookSlotCandidates,
    pub sprite: NpcLookSlotCandidates,
    /// V1.5：Portraiture 高清立绘候选槽位
    #[serde(default)]
    pub hd: NpcLookHdSlotCandidates,
    pub sets: Vec<NpcLookSetSummary>,
}

/// set_npc_look_choice 请求参数（游戏运行中也可调用，写入 choices.json 由内置模组轮询热切换）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SetNpcLookChoiceRequest {
    pub npc_id: String,
    /// `"portrait"` | `"sprite"` | `"both"` | `"hd"`
    pub kind: String,
    /// `None` 表示恢复默认（`hd` 槽位为跟随 Portraiture）；`kind == "hd"` 时可传 `"vanilla"` 或文件夹名；`kind == "both"` 时对不存在该套的类型写默认
    pub option_id: Option<String>,
}

/// set_npc_look_choice 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SetNpcLookChoiceResult {
    pub npc_id: String,
    pub display_name: String,
    pub kind: String,
    pub selected_portrait_id: Option<String>,
    pub selected_sprite_id: Option<String>,
    /// V1.5：当前高清立绘选择（`None` = 跟随 Portraiture，`Some("vanilla")` = 不用高清，`Some(folder)` = 指定文件夹）
    #[serde(default)]
    pub selected_hd_id: Option<String>,
    pub applied_portrait: bool,
    pub applied_sprite: bool,
    /// V1.5：本次调用是否修改或应用了 `hd` 槽位
    #[serde(default)]
    pub applied_hd: bool,
    pub portraiture_managed: bool,
    /// V1.5 / V1.6：分开选模式修改了普通立绘（未联动修改 `hd`），但当前角色存在优先显示的 Portraiture 高清立绘（且未选 `"vanilla"`）时为 `true`，供前端顺手提示
    #[serde(default)]
    pub hd_occluding_portrait: bool,
    /// V1.6：整套换（`kind == "both"`）切到有普通立绘且同套件无唯一对应高清的套时，后端自动把原本非 `"vanilla"` 的高清选择改成了 `"vanilla"`（不用高清）时为 `true`，供前端提示并提供「改回高清」
    #[serde(default)]
    pub hd_auto_disabled: bool,
    /// V1.6：本次调用修改前该角色的 `hd` 选择（`None` = 跟随 Portraiture，`Some("vanilla")` = 不用高清，其余为高清文件夹名）；当 `hd_auto_disabled == true` 时用于「改回高清」精准还原
    #[serde(default)]
    pub previous_hd_id: Option<String>,
    pub message: String,
}

/// reset_npc_look_choices 请求参数
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResetNpcLookChoicesRequest {
    /// 为空或 None 时重置全部 NPC
    #[serde(default)]
    pub npc_ids: Option<Vec<String>>,
    /// `"both"`（默认，重置立绘+行走图）| `"portrait"` | `"sprite"` | `"hd"` | `"all"`（立绘+行走图+高清全重置）
    #[serde(default)]
    pub kind: Option<String>,
}

/// apply_npc_look_set_to_all 请求参数：把所有有这一套的 NPC 都换成它
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyNpcLookSetToAllRequest {
    /// 套 id（`kind` 为 `"both"/"portrait"/"sprite"` 时取 `NpcLookSetSummary.id`；`kind == "hd"` 时取 `"vanilla"` 或高清文件夹名）
    pub set_id: String,
    /// `"both"`（默认）| `"portrait"` | `"sprite"` | `"hd"`
    #[serde(default)]
    pub kind: Option<String>,
}

/// apply_npc_look_set_to_all 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyNpcLookSetToAllResult {
    pub set_id: String,
    pub set_name: String,
    pub kind: String,
    /// 有这一套、被设成它的 NPC 数（含原本就是它的）
    pub applied_count: u64,
    /// 其中选择真的变了的 NPC 数
    pub changed_count: u64,
    /// 没有这一套、保持不变的 NPC 数
    pub skipped_count: u64,
    /// V1.6：整套换（`kind == "both"`）时高清立绘被自动从非 `"vanilla"` 改为 `"vanilla"`（不用高清）的 NPC 数
    #[serde(default)]
    pub hd_auto_disabled_count: u64,
    pub applied_npc_ids: Vec<String>,
    pub message: String,
}

/// reset_npc_look_choices 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResetNpcLookChoicesResult {
    pub reset_count: u64,
    pub reset_npc_ids: Vec<String>,
    pub message: String,
}

// ── O. V1.5 存档安全 A/B · 从存档启动 · 汉化总览 · 嵌套父子停用 ───────────

/// V1.5 F1：单个模组套件在某一存档新增内容类别上的统计与面向玩家短句
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveContentEntry {
    /// 类别键：`"items"` | `"locations"` | `"npcs"` | `"buildings"` | `"crops"` | `"farms"` | `"other"`
    pub category: String,
    /// 类别中文短名（如「物品」「地点」「角色」「建筑」「作物或果树」「农场类型」「其他」）
    pub label_zh: String,
    /// 新增条目计数（无法按条计数的框架内容包可为 0，仅展示 `summary_zh`）
    pub count: u64,
    /// 给玩家看的大白话短句（如「新增 23 种物品」「新增地点 2 处」「新增角色：艾莉莎」）
    pub summary_zh: String,
    /// 代表性条目或角色中文名样例（最多 5 项，供详情展开展示）
    #[serde(default)]
    pub examples: Vec<String>,
}

/// V1.5 F1：停用、卸载、切换玩法方案或切换互斥组预览时返回的单个存档内容风险条目
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveContentRiskItem {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    /// `"direct"` 本次直接要停用/卸载的模组 | `"cascade"` 因前置将被停用而连带失效的已启用下游模组
    pub reason_kind: String,
    /// `reason_kind == "cascade"` 时导致其连带失效的前置模组名称
    #[serde(default)]
    pub via_suite_name: Option<String>,
    /// 该模组会往存档里加的内容清单
    pub save_content: Vec<SaveContentEntry>,
}

/// V1.5 F2：游戏或 SMAPI 版本变化后可能不满足最低版本或兼容列表标为有问题的单个模组
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionAffectedMod {
    pub suite_key: String,
    pub display_name: String,
    pub installed_version: String,
    pub enabled_state: String,
    /// `"unmet_api"` | `"unmet_game"` | `"compat_broken"` | `"compat_unofficial"`
    pub reason_kind: String,
    /// 模组要求的最低版本（MinimumApiVersion 或 MinimumGameVersion）
    pub required_version: Option<String>,
    /// 给玩家看的大白话原因（如「需要 SMAPI 4.6.0 或更高版本」「兼容列表标为已损坏，有非官方修复版」）
    pub reason_zh: String,
    /// 是否已有可用更新或非官方修复版
    pub has_update: bool,
}

/// V1.5 F2：启动游戏前检测到的游戏 / SMAPI 版本变化与受影响模组检查报告
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionChangeCheck {
    pub game_changed: bool,
    pub smapi_changed: bool,
    pub old_game_version: Option<String>,
    pub new_game_version: Option<String>,
    pub old_smapi_version: Option<String>,
    pub new_smapi_version: Option<String>,
    /// 游戏本体已更新但 SMAPI 文件未更新时为 true
    pub smapi_lagging_behind_game: bool,
    /// 一句话变化摘要（能读出 DLL 版本时如「星露谷从 1.6.14 更新到了 1.6.15」，读不出时为「检测到游戏文件变了」）
    pub summary_zh: String,
    /// 给玩家看的大白话建议列表
    pub advice_zh: Vec<String>,
    /// manifest `MinimumApiVersion` 不满足当前 SMAPI 版本的模组
    pub unmet_api_mods: Vec<VersionAffectedMod>,
    /// manifest `MinimumGameVersion` 不满足当前游戏版本的模组
    pub unmet_game_mods: Vec<VersionAffectedMod>,
    /// 兼容列表在新版本下标为有问题或需换非官方修复版的已启用模组
    pub compat_problem_mods: Vec<VersionAffectedMod>,
}

/// V1.5 F3：上次游玩的已绑定存档与当时所选玩法方案不一致的提醒
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveProfileMismatchNotice {
    pub save_folder: String,
    pub farm_name: String,
    pub farmer_name: String,
    /// 上次游玩时处于激活态的方案 ID（当时未选任何方案时为 None）
    pub played_profile_id: Option<String>,
    /// 上次游玩时的方案显示名（未选方案时为「未选方案」）
    pub played_profile_name: String,
    /// 该存档原本绑定的方案 ID 列表
    pub bound_profile_ids: Vec<String>,
    /// 该存档原本绑定的方案名称列表
    pub bound_profile_names: Vec<String>,
    /// 读档识别来源：`"smapi_log"` | `"save_mtime"`
    pub detected_via: String,
    pub recorded_at: String,
    /// 给玩家看的大白话完整提醒（如「上次你用「方案 A」玩了绑定「方案 B」的存档「太阳」」）
    pub message_zh: String,
}

/// V1.5 F3：`launch_for_save` 按指定存档自动匹配玩法方案并启动游戏请求
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LaunchForSaveRequest {
    pub save_folder: String,
    /// 该存档绑定了多个方案时，由玩家选定后传入所选方案 ID
    #[serde(default)]
    pub chosen_profile_id: Option<String>,
    /// 为 true 时仅做切换与启动前预检，不改动 Mods、不备份、不启动游戏
    #[serde(default)]
    pub dry_run: bool,
    /// 玩家在 F1 存档风险弹窗确认继续切换时设为 true
    #[serde(default)]
    pub confirm_save_risk: bool,
    /// 玩家在 F1 风险弹窗选择「先备份当前方案绑定的存档再切换」时可额外指定的备份存档文件夹
    #[serde(default)]
    pub extra_backup_save_folder: Option<String>,
    /// 透传给 F2 启动检查：玩家确认已知悉游戏或 SMAPI 版本变化
    #[serde(default)]
    pub acknowledge_version_change: bool,
    /// 透传给 F2 启动检查：启动前先备份全部存档
    #[serde(default)]
    pub backup_all_saves: bool,
    /// 存档未绑定任何方案直接启动时是否备份该存档（None 时跟随设置 `auto_backup_save_on_launch`）
    #[serde(default)]
    pub backup_save: Option<bool>,
    /// 附加启动参数（None 时使用设置里的 `launch_args`）
    #[serde(default)]
    pub extra_args: Option<String>,
}

/// V1.5 F3：`launch_for_save` 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LaunchForSaveResponse {
    /// `"launched"` | `"launched_unbound"` | `"choose_profile"` | `"needs_save_risk_confirm"` | `"needs_version_confirm"` | `"dry_run"`
    pub status: String,
    /// `"single"` | `"multiple"` | `"unbound"`
    pub binding_state: String,
    pub save_folder: String,
    pub farm_name: String,
    /// 绑定了多个方案时返回的候选方案列表
    pub candidate_profiles: Vec<ModProfile>,
    /// 本次确定使用或已切换到的目标方案（未绑定时为 None）
    pub applied_profile: Option<ModProfile>,
    /// 当前激活方案（尤其 `launched_unbound` 时供前端询问「要把当前方案绑定给这个存档吗」）
    pub active_profile: Option<ModProfile>,
    /// 方案切换最小差分与 F1 存档风险预览/执行报告
    pub switch_report: Option<ProfileSwitchReport>,
    /// F1 确认时额外创建的旧方案存档备份记录
    pub extra_backup_created: Option<SaveBackupRecord>,
    /// F2 版本变化拦截检查结果（`status == "needs_version_confirm"` 时返回）
    pub version_change: Option<VersionChangeCheck>,
    /// 游戏启动结果（`launched` / `launched_unbound` 时返回，含启动前对该存档的备份记录）
    pub launch_result: Option<LaunchGameResult>,
    /// 给玩家看的中文状态提示
    pub message: String,
}

/// V1.5 F3：`resolve_save_profile_mismatch` 处理或关闭存档与方案不一致提醒
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResolveSaveProfileMismatchRequest {
    /// `"dismiss"` 仅关闭本条提醒 | `"rebind_to_played"` 把该存档改成绑定上次实际游玩的方案并关闭提醒
    pub action: String,
}

/// V1.5 F4：汉化总览各分类下的单个套件条目
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalizationOverviewSuiteItem {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    pub enabled_state: String,
    pub installed_version: String,
    pub nexus_mod_id: Option<String>,
    pub pairing_count: u64,
    #[serde(default)]
    pub pairing_names: Vec<String>,
    pub missing_zh_keys: u64,
    /// 是否含有 `i18n/default.json`（或拆分词典目录），第 8 类中为 true 的可直接跳去「补翻缺的中文」
    #[serde(default)]
    pub has_i18n_default: bool,
    /// 给玩家看的简短大白话说明（如「含 157 条英文词条」「内容文件里有英文文本」「纯贴图或框架，没有文字」）
    pub note_zh: String,
}

/// V1.5 F4：汉化总览 8 类中的单类统计与套件名单
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalizationOverviewGroup {
    /// 固定 8 类键之一：`builtin_i18n` | `native_cn` | `overlay_paired` | `overlay_unpaired` | `standalone_translation_mod` | `direct_content_cn` | `no_text` | `untranslated_with_text`
    pub kind: String,
    /// 固定展示序号 1..=8
    pub order: u32,
    /// 面向玩家的大白话分类名
    pub title_zh: String,
    /// 面向玩家的一句话说明
    pub description_zh: String,
    pub count: u64,
    pub items: Vec<LocalizationOverviewSuiteItem>,
}

/// V1.5 F4：`get_localization_overview` 顶层响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocalizationOverviewResponse {
    /// 纳入统计的全部用户模组套件总数（等于 8 类 `count` 之和）
    pub total_suites: u64,
    /// 不计入统计的内置模组与 SMAPI 自带组件数量
    pub excluded_builtin_count: u64,
    /// 已登记的汉化来源总条数
    pub total_pairings: u64,
    /// 顶部一句话说明（「只有第 3、4 类外部覆盖汉化需要登记汉化来源」）
    pub hint_zh: String,
    /// 按 1..=8 顺序固定返回的 8 个分类分组
    pub groups: Vec<LocalizationOverviewGroup>,
}

// ── S. V1.6 管家自更新（App Self-Update） ─────────────────────────────────

/// S 节：GitHub Releases `/latest` 解析出的最新版本完整信息
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppUpdateReleaseInfo {
    /// 规范化语义版本号（剥离前导 `v`/`V`，如 `"1.6.0"`）
    pub version: String,
    /// GitHub Release 原始 Tag 名（如 `"v1.6.0"`）
    pub tag_name: String,
    /// GitHub Release 标题
    pub name: String,
    /// ISO-8601 UTC 发布时间
    pub published_at: Option<String>,
    /// 更新说明 Markdown 正文（Release `body`）
    pub body: String,
    /// 该版本 GitHub Release 页面地址
    pub html_url: String,
    /// 单文件便携版资源文件名（如 `"SDV-Mod-Manager.exe"`）
    pub asset_name: String,
    /// 可执行文件字节大小
    pub asset_size: u64,
    /// 资源直接下载地址（`browser_download_url`）
    pub download_url: String,
    /// GitHub API 返回的原始摘要字段（如 `"sha256:3e15be02..."`）
    pub digest: String,
    /// 剥离 `sha256:` 前缀后的 64 位小写十六进制 SHA-256 摘要
    pub sha256: String,
}

/// S 节：`get_app_update_status` / `check_app_update` / `skip_app_update_version` 统一返回的管家自更新状态快照
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppUpdateStatus {
    /// 当前正在运行的管家版本号（`CARGO_PKG_VERSION`）
    pub current_version: String,
    /// 远端最新版本按语义化版本比较是否高于 `current_version`
    pub has_update: bool,
    /// 远端最新版本是否已被玩家标记为「跳过这个版本」
    pub is_skipped: bool,
    /// 是否应在启动/底部状态条主动提醒玩家（`has_update && !is_skipped && !pending_restart`）
    pub should_prompt: bool,
    /// 玩家当前跳过的版本号
    pub skipped_version: Option<String>,
    /// 上次成功联网检查的 ISO-8601 UTC 时间
    pub last_checked_at: Option<String>,
    /// 本次结果是否直接来自本地 6 小时节流缓存（未发起网络请求）
    pub from_cache: bool,
    /// 远端最新 Release 详情（从未成功检查过时为 `None`）
    pub latest: Option<AppUpdateReleaseInfo>,
    /// 当前是否正在后台流式下载新版 exe
    pub downloading: bool,
    /// 本地已下载并通过 SHA-256 校验、随时可替换的新版版本号
    pub downloaded_version: Option<String>,
    /// 已校验就绪的新版临时文件绝对路径
    pub downloaded_path: Option<String>,
    /// 是否已完成 exe 替换或版本回退、等待重启管家生效
    pub pending_restart: bool,
    /// 重启后将生效的目标版本号
    pub pending_restart_version: Option<String>,
    /// 待重启原因：`"upgrade"` | `"rollback"`
    pub restart_reason: Option<String>,
    /// `.exe.old` 与 `data/app_update_backup/manager.db` 是否同时存在且可安全回到上一版
    pub can_rollback: bool,
    /// 可回退的上一版版本号（从 `backup_meta.json` 读取）
    pub rollback_version: Option<String>,
    /// 升级前备份创建的 ISO-8601 UTC 时间
    pub rollback_backed_up_at: Option<String>,
    /// 当前便携版目标 `SDV-Mod-Manager.exe` 绝对路径
    pub exe_path: String,
    /// `exe` 所在目录当前是否具备写入与改名权限
    pub exe_dir_writable: bool,
    /// 星露谷或 SMAPI 当前是否正在运行（运行中禁止替换或回退）
    pub game_running: bool,
    /// 当前是否正处于闪退排查进行中（进行中禁止回退管家版本）
    #[serde(default)]
    pub bisect_active: bool,
    /// 是否必须立即重启管家（回退数据库后旧版表结构已变更，不可继续在当前进程使用，前端须移除「稍后手动重启」）
    #[serde(default)]
    pub must_restart_immediately: bool,
    /// 官方 GitHub Releases 下载页地址（异常兜底「打开下载页」使用）
    pub releases_page_url: String,
}

/// S 节：`check_app_update` 请求参数
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckAppUpdateRequest {
    /// `false`（默认）：启动自动检查，受 `auto_check_app_update` 开关与 6 小时缓存控制；`true`：手动检查，立即联网请求 GitHub
    #[serde(default)]
    pub force: bool,
}

/// S 节：`download_app_update` 请求参数
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadAppUpdateRequest {
    /// 可选限定期望下载的目标版本号；省略时下载当前检测到的最新版本
    #[serde(default)]
    pub version: Option<String>,
}

/// S 节：`download_app_update` 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppUpdateDownloadResult {
    /// 下载并通过 SHA-256 校验的版本号
    pub version: String,
    /// 位于 exe 同目录、已通过校验的待替换文件路径
    pub temp_path: String,
    /// 实际文件字节数
    pub size_bytes: u64,
    /// 校验通过的 64 位小写 SHA-256 摘要
    pub sha256: String,
    /// 若磁盘上已有同版本且 SHA-256 一致的待替换包则为 `true`
    pub reused_existing: bool,
    /// 给玩家看的大白话结果提示
    pub message: String,
    /// 更新后的全量自更新状态
    pub status: AppUpdateStatus,
}

/// S 节：`apply_app_update` 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppUpdateApplyResult {
    /// 替换前的运行版本号
    pub previous_version: String,
    /// 已替换到原名的新版版本号
    pub target_version: String,
    /// 新版 `SDV-Mod-Manager.exe` 绝对路径
    pub exe_path: String,
    /// 改名保留的旧版 `SDV-Mod-Manager.exe.old` 绝对路径
    pub old_exe_path: String,
    /// `data/app_update_backup` 备份目录绝对路径
    pub backup_dir: String,
    /// 给玩家看的大白话提示（「重启管家完成更新」）
    pub message: String,
    /// 更新后的全量自更新状态（`pending_restart: true`, `can_rollback: true`）
    pub status: AppUpdateStatus,
}

/// APP_UPDATE_SWAP_BROKEN 的 details.rename_steps 按执行顺序列出同目录手动改名操作。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateRenameStep {
    pub from_filename: String,
    pub to_filename: String,
}

/// S 节：`rollback_app_update` 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppUpdateRollbackResult {
    /// 换回的上一版版本号
    pub restored_version: Option<String>,
    /// 换回后的 `SDV-Mod-Manager.exe` 绝对路径
    pub exe_path: String,
    /// `data/manager.db` 是否已从升级前快照完整还原
    pub restored_db: bool,
    /// `data/settings.json` 是否已从升级前备份还原
    pub restored_settings: bool,
    /// 是否必须立即重启管家（回退成功后恒为 `true`，因数据库表结构已回到旧版，前端不可允许「稍后手动重启」）
    #[serde(default)]
    pub must_restart_immediately: bool,
    /// 给玩家看的大白话提示
    pub message: String,
    /// 更新后的全量自更新状态（`pending_restart: true`, `restart_reason: "rollback"`）
    pub status: AppUpdateStatus,
}

/// S 节：`skip_app_update_version` 请求参数
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkipAppUpdateRequest {
    /// 要跳过的版本号（如 `Some("1.6.0")`）；传 `None` 或空串取消跳过记录
    #[serde(default)]
    pub version: Option<String>,
}

// ── R. V1.6 进存档时的保护：存档模组识别、期望文件同步与游戏内读档拦截 ───────────

/// V1.6 R：`inspect_save_mods` 读取或重扫单个存档用到的存档内容模组请求
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InspectSaveModsRequest {
    pub save_folder: String,
    /// 为 true 时忽略缓存强制重新扫描该存档 XML 与附属文件
    #[serde(default)]
    pub force_rescan: bool,
}

/// V1.6 R：`sync_save_guard` 增量或全量同步内置模组 `save-guard.json` 期望文件请求
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncSaveGuardRequest {
    /// 为 true 时强制重新扫描全部存档，否则仅增量扫描主存档 mtime 变新的存档
    #[serde(default)]
    pub force_rescan: bool,
}

/// V1.6 R：单个存档识别出用到的「会往存档里加东西」的模组明细项
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveUsedModItem {
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    /// 读档时必须在 `Helper.ModRegistry.IsLoaded` 中全部加载的组件 UniqueID 列表
    pub required_unique_ids: Vec<String>,
    /// 本地 `Mods/` 中是否仍装有该模组
    pub installed: bool,
    /// `required_unique_ids` 对应组件在当前 `Mods/` 下是否全部处于实际启用可加载态
    pub currently_enabled: bool,
    /// 是否因外层父模组或目录停用而连带停用
    #[serde(default)]
    pub parent_disabled: bool,
    /// 识别来源：`"save_scan"` | `"manager_history"` | `"both"`
    pub source: String,
    /// 该模组会往存档里新增的内容分类摘要
    pub save_content: Vec<SaveContentEntry>,
    /// 本存档内实际扫描命中的证据短句（如「存档中含 58 处地点、14 位角色、3 座建筑」）
    pub save_evidence_zh: Option<String>,
    /// 缺少该模组进档并睡觉存档的大白话后果说明
    pub consequence_zh: String,
}

/// V1.6 R：`inspect_save_mods` 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveModsDetailResponse {
    pub save_folder: String,
    pub farm_name: String,
    pub farmer_name: String,
    pub save_size_bytes: u64,
    pub bound_profile_ids: Vec<String>,
    pub bound_profile_names: Vec<String>,
    pub active_profile_id: Option<String>,
    pub active_profile_name: Option<String>,
    /// 该存档已绑定方案且当前激活方案不在绑定列表中时为 true
    pub profile_mismatch: bool,
    pub from_cache: bool,
    pub scan_duration_ms: u64,
    pub scanned_at: String,
    pub missing_mod_count: u64,
    pub uninstalled_mod_count: u64,
    pub used_mods: Vec<SaveUsedModItem>,
}

/// V1.6 R：`get_save_guard_status` 中单个存档的保护摘要
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveGuardSaveSummary {
    pub save_folder: String,
    pub farm_name: String,
    pub farmer_name: String,
    pub bound_profile_ids: Vec<String>,
    pub bound_profile_names: Vec<String>,
    pub profile_mismatch: bool,
    pub used_mod_count: u64,
    pub missing_mod_count: u64,
    pub uninstalled_mod_count: u64,
    /// 最多前 5 个当前缺失模组的显示名，供列表卡片直接预览
    pub missing_mod_names: Vec<String>,
    /// `"ok"` | `"missing_mods"` | `"profile_mismatch"` | `"both"` | `"unscanned"`
    pub status_kind: String,
    /// 面向玩家的一句话中文状态摘要
    pub status_zh: String,
    pub last_scanned_at: Option<String>,
}

/// 保护状态的首个阻塞原因。manifest 系列专指 save-guard.json。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveGuardReason {
    Ready,
    #[default]
    NotInstalled,
    Disabled,
    VersionTooLow,
    BisectPaused,
    DllMissing,
    SwitchOff,
    SwitchUnknown,
    ManifestMissing,
    ManifestCorrupt,
    ManifestUnsupported,
    ManifestBisectStale,
}

/// V1.6 R：`get_save_guard_status` 顶层响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SaveGuardStatusResponse {
    pub builtin_installed: bool,
    pub builtin_enabled: bool,
    pub builtin_version: Option<String>,
    pub bundled_version: String,
    /// 已装内置模组版本 >= 1.2.0 且处于启用态时为 true
    pub builtin_supports_save_guard: bool,
    pub update_available: bool,
    pub builtin_rel_path: Option<String>,
    pub expectation_file_exists: bool,
    pub expectation_generated_at: Option<String>,
    pub expectation_file_path: Option<String>,
    pub active_profile_id: Option<String>,
    pub active_profile_name: Option<String>,
    pub bisect_active: bool,
    /// 仅 guard_reason 为 ready 时为 true
    pub guard_ready: bool,
    #[serde(default)]
    pub guard_reason: SaveGuardReason,
    /// 选中组件实际所属的套件，可直接传给 get_mod_configs。
    pub builtin_suite_key: Option<String>,
    pub hint_zh: String,
    pub saves: Vec<SaveGuardSaveSummary>,
}

/// V1.6 R：`sync_save_guard` 响应
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncSaveGuardResult {
    /// 内置模组已安装且 `save-guard.json` 已落盘时为 true
    pub synced: bool,
    /// 本次同步内容发生变化并实际改写磁盘文件时为 true
    pub wrote_file: bool,
    /// 游戏运行期间跳过写盘并记为待写标记时为 true（将在退出游戏后自动同步）
    #[serde(default)]
    pub deferred: bool,
    pub expectation_file_path: Option<String>,
    pub generated_at: String,
    pub total_saves: u64,
    pub rescanned_saves: u64,
    pub cached_saves: u64,
    pub scan_duration_ms: u64,
    pub message: String,
}

// ── Q. V1.6 启动加速与耗时体检（Boot Performance & Load Optimizations） ────────

/// V1.6 Q 节：启动过程中的单个阶段耗时拆分条目
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootStageTiming {
    /// 固定 8 阶段键：`smapi_init` | `mod_metadata_scan` | `dll_load_and_entry` | `game_load_content` | `game_launched_event` | `cp_first_tick_parse` | `first_tick_asset_propagation` | `locale_switch_propagation`
    pub stage_key: String,
    /// 固定展示序号 1..=8
    pub order: u32,
    /// 面向玩家的中文阶段名称
    pub title_zh: String,
    /// 该阶段墙钟耗时（毫秒）
    pub duration_ms: u64,
    /// 占总启动耗时的百分比（0.0..=100.0，保留 1 位小数）
    pub share_pct: f64,
    /// 距离启动基准的起始毫秒偏移
    pub start_offset_ms: u64,
    /// 距离启动基准的结束毫秒偏移
    pub end_offset_ms: u64,
    /// 依据的起始日志行号
    #[serde(default)]
    pub start_line: Option<u64>,
    /// 依据的结束日志行号
    #[serde(default)]
    pub end_line: Option<u64>,
    /// 面向玩家的大白话说明（含无法归咎于单模组时的群体归因描述）
    pub explain_zh: String,
    /// 阶段内部若包含游戏自报 Stopwatch（如 `Instance_LoadContent`），单独附上毫秒数供核对，不与并发阶段重复相加
    #[serde(default)]
    pub internal_elapsed_ms: Option<u64>,
}

/// V1.6 Q 节：高置信度可归因到具体模组或内容包的启动耗时条目（低置信度不入此表）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootModTimingAttribution {
    /// 日志中打印的模组或内容包名称
    pub mod_name: String,
    /// 匹配到的本地模组套件 `suite_key`
    #[serde(default)]
    pub matched_suite_key: Option<String>,
    /// 匹配到的本地套件显示名
    #[serde(default)]
    pub display_name: Option<String>,
    /// 本地所属中文分类目录
    #[serde(default)]
    pub category: Option<String>,
    /// 归因累计或自报耗时（毫秒）
    pub duration_ms: u64,
    /// 命中次数（例如同一界面包在首帧和中文语言切换时共合成 4 次大贴图）
    pub hit_count: u64,
    /// 主要发生所在的启动阶段键
    pub stage_key: String,
    /// 归因依据类别：`self_reported`（模组自报 Stopwatch）| `smapi_asset_edit`（SMAPI 资源编辑完成时间戳差）| `exclusive_log_block`（框架连续独占日志块）
    pub evidence_kind: String,
    /// 归因置信度：仅输出 `exact` 或 `high`
    pub confidence: String,
    /// 涉及的目标资源名样例（最多 5 个）
    #[serde(default)]
    pub target_assets: Vec<String>,
    /// 依据的日志行号样例（最多 10 个）
    #[serde(default)]
    pub line_numbers: Vec<u64>,
    /// 面向玩家的一句话说明
    pub summary_zh: String,
}

/// V1.6 Q 节：体检建议附带的结构化建议操作（前端确认后复用既有 IPC 如 `toggle_mods`，后端不新增专用命令）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootAdvisorySuggestedAction {
    /// 建议调用的既有命令类型：`"toggle_mods"`
    pub kind: String,
    /// 传给 `toggle_mods` 的 `target_type`（固定 `"suite"`）
    pub target_type: String,
    /// 目标套件 `suite_key`（如 `"nexus:37301"`）
    pub suite_key: String,
    /// 目标套件显示名（如 `"SinZational Speedy Solutions"`）
    pub display_name: String,
    /// 建议设置的启用状态（停用为 `false`）
    pub enable: bool,
    /// 目标套件当前是否处于实际启用状态
    pub currently_enabled: bool,
    /// 面向玩家的大白话后果说明（预计节省秒数、修复丢音效、未实测边界与可撤销说明）
    pub consequence_zh: String,
}

/// V1.6 Q 节：只读启动体检发现的运行环境或配置优化提示
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootHealthAdvisory {
    /// 规则编号：`unstreamed_music_ogg` | `duplicate_ui_themes` | `integrated_gpu_detected` | `verbose_debug_logging` | `speedy_audio_file_lock_race` | `stardropium_sinz_cache_conflict`
    pub advisory_id: String,
    /// 严重度/提示级别：`recommend` | `info` | `warning`
    pub severity: String,
    /// 面向玩家的标题
    pub title_zh: String,
    /// 面向玩家的详细白话原因
    pub detail_zh: String,
    /// 预计收益说明
    #[serde(default)]
    pub estimated_saving_zh: Option<String>,
    /// 前端可提供的快捷动作类型：`apply_boot_optimization` | `open_exclusive_group` | `open_mod_config` | `toggle_mods` | `system_graphics_guide` | `none`
    pub action_kind: String,
    /// 快捷动作参数（如 `"music_stream_vorbis"`、`"ui_themes"` 或 `suite_key`）
    #[serde(default)]
    pub action_target: Option<String>,
    /// 关联的模组套件列表
    #[serde(default)]
    pub related_suite_keys: Vec<String>,
    /// 可选结构化建议操作（如缓存冲突且双方均启用时，携带前端调用 `toggle_mods` 所需的全部字段与后果说明）
    #[serde(default)]
    pub suggested_action: Option<BootAdvisorySuggestedAction>,
}

/// V1.6 Q 节：单份 SMAPI 日志的完整启动耗时剖析结果
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootTimingBreakdown {
    /// 计时来源：`live_watch`（管家实时启动亚秒级采样）| `log_seconds`（离线日志整秒解析）
    pub timing_source: String,
    /// 时间戳精度毫秒（实时追踪为 500，离线整秒日志为 1000）
    pub precision_ms: u64,
    /// 日志是否已到达标题画面真正就绪锚点
    pub reached_title_ready: bool,
    /// 命中的标题就绪锚点类型：`locale_set` | `first_tick_propagated` | `window_client_size` | `console_help_fallback`
    #[serde(default)]
    pub title_ready_anchor: Option<String>,
    /// 标题就绪锚点所在日志行号
    #[serde(default)]
    pub title_ready_line: Option<u64>,
    /// 进程冷启动到首行日志落盘毫秒数（仅管家实时启动时填充）
    #[serde(default)]
    pub process_spawn_ms: Option<u64>,
    /// 到 `Mods loaded and ready!` 的毫秒数（传统 DLL 加载完成点）
    #[serde(default)]
    pub mods_ready_ms: Option<u64>,
    /// 从启动到标题画面真正就绪的总毫秒数
    #[serde(default)]
    pub total_to_title_ms: Option<u64>,
    /// 日志中识别到的运行显卡名称（`Running on GPU: ...`）
    #[serde(default)]
    pub gpu_name: Option<String>,
    /// 是否检测为集成显卡（核显）
    #[serde(default)]
    pub is_integrated_gpu: bool,
    /// 按顺序拆分的 8 个启动阶段
    #[serde(default)]
    pub stages: Vec<BootStageTiming>,
    /// 高置信度慢模组归因列表（按耗时降序，最多 20 项）
    #[serde(default)]
    pub slow_mods: Vec<BootModTimingAttribution>,
    /// 基于日志识别到的体检提示
    #[serde(default)]
    pub advisories: Vec<BootHealthAdvisory>,
}

/// V1.6 Q 节：两次启动之间的单个模组变动项
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootModChangeItem {
    /// 变动类型：`installed` | `uninstalled` | `updated` | `enabled` | `disabled`
    pub change_kind: String,
    pub suite_key: String,
    pub display_name: String,
    pub category: String,
    #[serde(default)]
    pub old_version: Option<String>,
    #[serde(default)]
    pub new_version: Option<String>,
}

/// V1.6 Q 节：某次启动与对比基准（默认上一次已完成启动）的耗时及模组增删改启停差异
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootRunDiff {
    pub previous_run_id: String,
    pub previous_launched_at: String,
    #[serde(default)]
    pub previous_profile_name: Option<String>,
    #[serde(default)]
    pub previous_total_ms: Option<u64>,
    /// 本次总耗时减去对比基准总耗时（正数代表变慢，负数代表变快）
    #[serde(default)]
    pub delta_ms: Option<i64>,
    /// 实际生效模组集合指纹是否发生变化
    pub fingerprint_changed: bool,
    #[serde(default)]
    pub installed: Vec<BootModChangeItem>,
    #[serde(default)]
    pub uninstalled: Vec<BootModChangeItem>,
    #[serde(default)]
    pub updated: Vec<BootModChangeItem>,
    #[serde(default)]
    pub enabled: Vec<BootModChangeItem>,
    #[serde(default)]
    pub disabled: Vec<BootModChangeItem>,
    /// 期间管家加载优化项的开关变化说明
    #[serde(default)]
    pub optimization_changes: Vec<String>,
    /// 给玩家看的一句话结论（如「这次慢了 41 秒，可能是新装的『星洛谷音乐包 V1.1』等 2 个模组」）
    pub summary_zh: String,
}

/// V1.6 Q 节：单次从管家启动游戏的耗时历史摘要（存于 SQLite `boot_runs` 表，最多保留 50 条）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootRunSummary {
    pub run_id: String,
    pub launched_at: String,
    #[serde(default)]
    pub ready_at: Option<String>,
    /// `completed` | `exited_before_title` | `crashed` | `timeout` | `aborted`
    pub status: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub profile_name: Option<String>,
    #[serde(default)]
    pub target_save_folder: Option<String>,
    #[serde(default)]
    pub game_version: Option<String>,
    #[serde(default)]
    pub smapi_version: Option<String>,
    /// 实际启用的用户套件数（不含随父目录停用项与内置组件）
    pub enabled_suite_count: u64,
    /// 实际被 SMAPI 加载的组件总数
    pub enabled_component_count: u64,
    pub loaded_mod_count: u64,
    pub content_pack_count: u64,
    /// 启用组件集合（含版本号与相对路径）的 SHA-256 短指纹（16 位十六进制）
    pub mods_fingerprint: String,
    /// `live_watch` | `log_seconds`
    pub timing_source: String,
    #[serde(default)]
    pub mods_ready_ms: Option<u64>,
    #[serde(default)]
    pub total_to_title_ms: Option<u64>,
    #[serde(default)]
    pub delta_vs_prev_ms: Option<i64>,
    #[serde(default)]
    pub diff_summary_zh: Option<String>,
    /// 最慢的前 3 个阶段摘要
    #[serde(default)]
    pub top_stages: Vec<BootStageTiming>,
    /// 最慢的前 3 个高置信度模组摘要
    #[serde(default)]
    pub top_slow_mods: Vec<BootModTimingAttribution>,
    /// 本次启动时已启用的管家优化项 ID 列表（如 `["music_stream_vorbis"]`）
    #[serde(default)]
    pub applied_optimizations: Vec<String>,
    /// `./data/boot_logs/<run_id>.txt` 日志快照是否仍在保留期内（最近 20 份）
    #[serde(default)]
    pub has_log_snapshot: bool,
}

/// V1.6 Q 节：`list_boot_runs` 请求参数
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ListBootRunsRequest {
    /// 返回条数上限（默认 50，最大 50）
    #[serde(default)]
    pub limit: Option<u32>,
    /// 可选按玩法方案 ID 筛选
    #[serde(default)]
    pub profile_id: Option<String>,
}

/// V1.6 Q 节：`list_boot_runs` 响应
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootRunListResponse {
    pub runs: Vec<BootRunSummary>,
    pub total_recorded: u64,
    /// 结构化记录保留条数上限（固定 50）
    pub retention_limit: u32,
    /// 原始启动日志快照保留份数上限（固定 20）
    pub log_snapshot_retention_limit: u32,
    #[serde(default)]
    pub latest_completed: Option<BootRunSummary>,
    #[serde(default)]
    pub latest_diff: Option<BootRunDiff>,
    #[serde(default)]
    pub fastest_total_ms: Option<u64>,
    #[serde(default)]
    pub median_total_ms: Option<u64>,
}

/// V1.6 Q 节：`get_boot_run_detail` 请求参数
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootRunDetailRequest {
    /// 指定启动记录 ID；与 `log_path` 均为空时默认取最新启动记录，无记录则回退解析 `SMAPI-latest.txt`
    #[serde(default)]
    pub run_id: Option<String>,
    /// 直接只读剖析指定 SMAPI 日志文件（文件名或路径）
    #[serde(default)]
    pub log_path: Option<String>,
    /// 可选指定与哪一条历史启动记录做差异对比；省略时默认对比紧邻的上一次已完成启动
    #[serde(default)]
    pub compare_with_run_id: Option<String>,
}

/// V1.6 Q 节：`get_boot_run_detail` 响应
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootRunDetailResponse {
    #[serde(default)]
    pub run: Option<BootRunSummary>,
    #[serde(default)]
    pub log_path: Option<String>,
    pub breakdown: BootTimingBreakdown,
    #[serde(default)]
    pub diff: Option<BootRunDiff>,
}

/// V1.6 Q 节：音乐边播边读优化扫描命中的单个内容包预览明细
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MusicStreamModPreview {
    #[serde(default)]
    pub suite_key: Option<String>,
    pub unique_id: String,
    pub display_name: String,
    pub category: String,
    /// 符合条件（`Category == "Music"`、全 `.ogg`、原始未开启流式、体积 >= 128 KiB、无动态配置条件）的长音轨数
    pub eligible_music_track_count: u64,
    /// 符合条件的长音轨关联 OGG 总字节数
    pub eligible_ogg_bytes: u64,
    /// 该包内原本就已开启 `StreamedVorbis: true` 的曲目数
    pub already_streamed_count: u64,
    /// 该包内保持不动、绝不触碰的 `Sound` 音效数
    pub untouched_sound_count: u64,
    /// 该包内保持不动的 `Ambient` 环境音数
    pub untouched_ambient_count: u64,
    /// 代表性曲目字典键样例（最多 5 项）
    #[serde(default)]
    pub sample_cue_ids: Vec<String>,
}

/// V1.6 Q 节：单项零玩法影响加载优化的当前状态与预览
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootOptimizationItemPreview {
    /// 优化项固定标识：如 `"music_stream_vorbis"`
    pub optimization_id: String,
    /// 面向玩家的名称：如 `"[管家] 音乐边播边读"`
    pub title_zh: String,
    /// 对应内置组件 UniqueID：如 `"SdvModManager.MusicStream"`
    pub builtin_unique_id: String,
    /// 在 `Mods/` 下的相对安装路径：如 `"[管家] 音乐边播边读"`
    pub target_rel_path: String,
    /// 当前状态：`not_applied` | `applied` | `outdated` | `disabled` | `not_needed`
    pub status: String,
    /// 是否承诺零玩法与画面/听感影响
    pub zero_gameplay_impact: bool,
    /// 大白话作用原理说明
    pub what_it_does_zh: String,
    /// 安全边界承诺列表
    #[serde(default)]
    pub safety_boundaries_zh: Vec<String>,
    pub eligible_mod_count: u64,
    pub eligible_track_count: u64,
    pub eligible_ogg_bytes: u64,
    pub already_streamed_track_count: u64,
    pub untouched_sound_or_wav_count: u64,
    /// 若检测到本机已启用同类加速模组（如 `SinZational Speedy Solutions` 或手工流式包）时记录其名称
    #[serde(default)]
    pub external_accelerator_detected: Option<String>,
    /// 如实的预期收益说明
    pub expected_benefit_zh: String,
    /// 补充提醒说明
    #[serde(default)]
    pub notes_zh: Vec<String>,
    /// 命中的音乐内容包明细
    #[serde(default)]
    pub affected_mods: Vec<MusicStreamModPreview>,
}

/// V1.6 Q 节：`preview_boot_optimizations` 响应
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootOptimizationPreviewResponse {
    pub items: Vec<BootOptimizationItemPreview>,
    #[serde(default)]
    pub advisories: Vec<BootHealthAdvisory>,
}

/// V1.6 Q 节：`apply_boot_optimization` 请求参数
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ApplyBootOptimizationRequest {
    pub optimization_id: String,
    #[serde(default)]
    pub dry_run: bool,
}

/// V1.6 Q 节：`revert_boot_optimization` 请求参数
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RevertBootOptimizationRequest {
    pub optimization_id: String,
    /// `"trash"`（默认，软卸载移入回收站并记 `uninstall` 事务）| `"disable"`（`.` 前缀原地停用并记 `toggle` 事务）
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

/// V1.6 Q 节：`apply_boot_optimization` / `revert_boot_optimization` 执行结果
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BootOptimizationActionResult {
    pub optimization_id: String,
    /// `applied` | `updated` | `enabled` | `disabled` | `trashed` | `noop` | `dry_run`
    pub action: String,
    pub dry_run: bool,
    #[serde(default)]
    pub job_id: Option<String>,
    #[serde(default)]
    pub trash_id: Option<String>,
    pub patched_mod_count: u64,
    pub patched_track_count: u64,
    pub patched_ogg_bytes: u64,
    pub message: String,
    pub item: BootOptimizationItemPreview,
}
