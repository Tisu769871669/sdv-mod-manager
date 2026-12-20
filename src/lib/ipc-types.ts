// SDV Mod Manager — M0 共享 IPC TypeScript 类型定义
// 严格对齐 docs/IPC_CONTRACT.md 与 src-tauri/src/models.rs（全 snake_case）

export interface AppErrorPayload {
  error: string;
  message: string;
  details?: unknown;
}

export interface SimpleOk {
  ok: boolean;
  message?: string | null;
}

export type EnabledState = "enabled" | "disabled" | "partial";

export type PriorityTier = "framework" | "expansion" | "normal" | "cosmetic";

export type LocalizationMode =
  | "builtin_i18n"
  | "overlay_translation"
  | "standalone_translation_mod"
  | "direct_content_cn"
  | "native_cn"
  | "untranslated";

export type DualTrackStatus =
  | "up_to_date"
  | "both_updatable_synced"
  | "translation_lagging"
  | "translation_only_update"
  | "base_only_update"
  | "direct_cn_warning"
  | "untracked";

export type TranslationKind =
  | "nexus_overlay"
  | "standalone_mod"
  | "github_overlay"
  | "custom_url";

export type SourceType = "nexus" | "github" | "moddrop" | "curseforge" | "custom";

export type StagingRole =
  | "base_update"
  | "standalone_translation"
  | "overlay_translation"
  | "mixed_bundle"
  | "new_mod"
  | "portraiture_pack"
  | "unknown";

export type I18nStrategy = "merge_missing" | "prefer_vault" | "keep_new";

export type AppEventType =
  | "scan_progress"
  | "discover_progress"
  | "download_progress"
  | "staging_updated"
  | "install_progress"
  | "translate_progress"
  | "nxm_received"
  | "profile_switched"
  | "smapi_launch_update"
  | "game_status_changed"
  | "npc_looks_updated"
  | "app_update_progress"
  | "save_guard_updated";

export interface AppEvent {
  event_type: AppEventType;
  job_id?: string | null;
  current: number;
  total: number;
  message: string;
  data?: unknown;
  timestamp: string;
}

// ── A. Health, Overview & Environment ────────────────────────────────────

export interface HealthStatus {
  status: string;
  version: string;
  platform: string;
  portable_data_dir: string;
  game_running: boolean;
  active_profile_id: string | null;
  active_profile_name: string | null;
}

export interface StardropDriftInfo {
  detected: boolean;
  stardrop_path: string | null;
  active_path: string | null;
}

export interface OverviewCounts {
  total_manifests: number;
  total_suites: number;
  enabled_suites: number;
  disabled_suites: number;
  partial_suites: number;
  base_updatable: number;
  both_updatable_synced: number;
  translation_lagging: number;
  translation_only_update: number;
  direct_cn_warning: number;
  github_auto_updatable: number;
  paired_translations: number;
  overlay_unpaired: number;
  deferred_count: number;
  staged_archives: number;
  missing_deps_count: number;
  duplicate_ids_count: number;
  smapi_error_count: number;
  smapi_warning_count: number;
  trash_count: number;
  /** V1.3: SMAPI 官方兼容列表标为已损坏 / 已停更 / 已过时的模组数 */
  compat_broken_count: number;
  /** V1.3: 有非官方修复版的模组数 */
  compat_unofficial_count: number;
  /** 未暂缓的可更新套件主计数（等于 base_updatable + translation_only_update） */
  active_updatable?: number;
  /** 已暂缓但存在可用更新的套件数 */
  deferred_updatable?: number;
}

export interface CategoryNode {
  name: string;
  total: number;
  enabled: number;
  disabled: number;
  updatable: number;
  issues: number;
  disk_bytes: number;
}

export interface OverviewResponse {
  game_dir: string;
  mods_dir: string;
  saves_dir: string;
  smapi_log_path: string | null;
  portable_data_dir: string;
  game_version: string | null;
  smapi_installed_version: string | null;
  smapi_latest_version: string | null;
  smapi_update_url: string | null;
  smapi_update_available: boolean;
  last_scan_at: string | null;
  last_scan_ms: number | null;
  last_check_at: string | null;
  game_running: boolean;
  nxm_registered: boolean;
  nexus_account_mode: "free" | "premium";
  active_profile_id: string | null;
  active_profile_name: string | null;
  stardrop_path_mismatch: StardropDriftInfo;
  /** V1.5 F3：上次游玩的已绑定存档与当时所选玩法方案不一致的提醒 */
  save_profile_mismatch?: SaveProfileMismatchNotice | null;
  counts: OverviewCounts;
  categories: CategoryNode[];
}

export interface ScanRequest {
  check_remote: boolean;
  check_paired_translations: boolean;
  check_smapi: boolean;
}

export interface ScanResponse {
  job_id: string;
  scan_ms: number;
  overview: OverviewResponse;
  /** 本次扫描同步 looks.json 时清理掉的失效 NPC 外观选择（已回退默认） */
  npc_look_cleaned_choices?: NpcLookCleanedChoice[];
}

export interface DetectedPaths {
  game_dir: string | null;
  mods_dir: string | null;
  saves_dir: string | null;
  smapi_log_dir: string | null;
  seven_zip_path: string | null;
  game_version: string | null;
  smapi_version: string | null;
  stardrop_path_mismatch: StardropDriftInfo;
}

// ── B. Module 1: Mod Assets, Toggle, Tags, Move, Uninstall ───────────────

export interface DependencyRef {
  unique_id: string;
  minimum_version: string | null;
  is_required: boolean;
  is_content_pack_for: boolean;
  resolved_suite_key: string | null;
  status: "ok" | "missing" | "disabled" | "outdated";
}

export interface ModComponent {
  unique_id: string;
  name: string;
  author: string;
  installed_version: string;
  minimum_api_version: string | null;
  /** V1.5 F2：manifest 声明的最低星露谷游戏版本（MinimumGameVersion） */
  minimum_game_version?: string | null;
  rel_path: string;
  folder_name: string;
  category: string;
  enabled: boolean;
  /** V1.5 F5-2：外层父模组或包装目录以 `.` 开头停用，SMAPI 实际不会加载（不改 enabled 原口径） */
  parent_disabled?: boolean;
  /** V1.5 F5-2：导致随父级停用的父模组名称或外层目录名 */
  disabled_parent_name?: string | null;
  disk_bytes: number;
  raw_update_keys: string[];
  normalized_update_keys: string[];
  is_subordinate: boolean;
  has_config: boolean;
  has_i18n_default: boolean;
  has_i18n_zh: boolean;
  zh_files: string[];
  zh_newer_than_manifest: boolean;
  cjk_in_content_or_manifest: boolean;
  /** i18n/default.json 本身是中文（直接覆盖了英文原文） */
  cn_default_json?: boolean;
  /** i18n/ 与 config.json 之外的 JSON 里直写了玩家可见中文 */
  cjk_visible_json?: boolean;
  /** 是否为模组管家内置组件（如 SdvModManager.NpcLook） */
  is_builtin?: boolean;
  dependencies: DependencyRef[];
}

export interface TranslationPairing {
  id: number;
  suite_key: string;
  translation_kind: TranslationKind;
  source_type: SourceType;
  source_id: string;
  translation_unique_id: string | null;
  translation_name: string;
  translation_url: string;
  installed_version: string | null;
  latest_version: string | null;
  latest_file_id: number | null;
  latest_file_name: string | null;
  updated_at: string | null;
  endorsements: number;
  verified_by_user: boolean;
  notes: string;
  /** 已安装对应的远端文件 ID（与 latest_file_id 一致时视为已最新） */
  installed_file_id?: number | null;
}

export interface ModSuite {
  suite_key: string;
  display_name: string;
  category: string;
  primary_unique_id: string;
  author: string;
  installed_version: string;
  latest_version: string | null;
  enabled_state: EnabledState;
  enabled_count: number;
  component_count: number;
  disk_bytes: number;
  last_load_ms: number | null;
  tags: string[];
  has_base_update: boolean;
  update_source: string | null;
  nexus_mod_id: string | null;
  github_repo: string | null;
  base_url: string | null;
  base_direct_file_url: string | null;
  auto_downloadable: boolean;
  priority_tier: PriorityTier;
  localization_mode: LocalizationMode;
  dual_track_status: DualTrackStatus;
  direct_cn_risk: boolean;
  deferred_until_translation: boolean;
  smapi_status: string;
  smapi_message: string | null;
  /** V1.3: 结构化 SMAPI 官方兼容状态 */
  compat: SmapiCompat;
  missing_dep_count: number;
  smapi_log_error_count: number;
  smapi_log_warning_count: number;
  missing_zh_keys: number;
  changed_en_keys: number;
  /** 是否为模组管家内置组件套件（不查更新、不进汉化、不进互斥组建议） */
  is_builtin?: boolean;
  /** V1.5 F1：是否会往存档里新增物品、地点、角色、建筑、作物或农场类型等内容 */
  adds_to_save?: boolean;
  /** V1.5 F1：按类别汇总的存档新增内容与给玩家看的短句 */
  save_content?: SaveContentEntry[];
  /** V1.5 F5-2：套件自身无实际可加载组件、但存在随外层父模组或目录停用的子组件（界面显示「随父模组停用」并计入停用数） */
  parent_disabled?: boolean;
  /** V1.5 F5-2：导致随父级停用的父模组或外层目录显示名 */
  disabled_parent_name?: string | null;
  components: ModComponent[];
  translation_pairings: TranslationPairing[];
  thumbnail_url: string | null;
  has_local_avatar: boolean;
  /** V1.2: 1 行中文功能简介（原版中文 / 机翻 / 手动编辑），未汉化时为空 */
  summary_zh?: string | null;
}

export interface SuiteQuery {
  search?: string | null;
  category?: string | null;
  enabled_filter?: "all" | "enabled" | "disabled" | "partial" | null;
  dual_track_status?: DualTrackStatus | null;
  localization_mode?: LocalizationMode | null;
  priority_tier?: PriorityTier | null;
  tag?: string | null;
  has_issues_only?: boolean | null;
  updatable_only?: boolean | null;
  has_pairing?: boolean | null;
  sort?: "name" | "priority" | "status" | "category" | "size" | "load_time" | null;
  /** V1.3: 兼容状态筛选：具体状态，或 problem（已损坏/已停更/已过时）、unofficial（有非官方修复）、attention（全部需要留意的） */
  compat_status?: CompatStatus | "problem" | "unofficial" | "attention" | null;
  /** V1.5 F1：可选仅筛选会往存档里加东西的模组 */
  adds_to_save_only?: boolean | null;
}

export interface SuiteListResponse {
  items: ModSuite[];
  total: number;
}

export interface SuiteKeyPayload {
  suite_key: string;
}

export interface DependentSummary {
  suite_key: string;
  display_name: string;
  unique_id: string;
  category: string;
  enabled: boolean;
  via_dependency_id: string;
}

export interface ModSuiteDetail {
  suite: ModSuite;
  dependents: DependentSummary[];
  smapi_log_entries: SmapiLogEntry[];
}

export interface DisableImpactRequest {
  target_type: "suite" | "component" | "category";
  targets: string[];
}

export interface DisableImpactResponse {
  target_component_count: number;
  affected_dependents: DependentSummary[];
  /** V1.5 F1：本次停用涉及（含直接停用与连带失效）的会往存档里加东西的模组清单 */
  save_content_risks?: SaveContentRiskItem[];
  /** V1.5 F1：当前激活方案绑定的存档文件夹（无绑定时为 null，由前端让玩家选择存档） */
  active_bound_save_folder?: string | null;
  /** V1.5 F1：当前激活方案绑定存档的农场名 */
  active_bound_save_farm_name?: string | null;
}

export interface ToggleModsRequest {
  target_type: "suite" | "component" | "category";
  targets: string[];
  enable: boolean;
  cascade_dependents: boolean;
  dry_run: boolean;
}

export interface ToggleModsResult {
  job_id: string | null;
  changed_count: number;
  skipped_count: number;
  affected_dependents: DependentSummary[];
  renamed_paths: Array<{ from: string; to: string }>;
  npc_look_cleaned_choices?: NpcLookCleanedChoice[];
  /** V1.5 F1：停用（尤其 dry_run 预览）涉及的会往存档里加东西的模组风险清单 */
  save_content_risks?: SaveContentRiskItem[];
  /** V1.5 F5-2：单独启用随父级停用的子模组但父模组仍停用时的中文提示 */
  parent_disabled_warning?: string | null;
}

export interface TagCount {
  tag: string;
  count: number;
}

export interface SetTagsRequest {
  suite_key: string;
  tags: string[];
}

export interface CreateCategoryRequest {
  name: string;
}

export interface MoveCategoryRequest {
  suite_key: string;
  target_category: string;
}

export interface UninstallRequest {
  suite_keys: string[];
  include_orphan_translations: boolean;
  /** V1.5 F1：为 true 时仅预览卸载涉及的存档内容风险与孤儿汉化包，不移动文件 */
  dry_run?: boolean;
}

export interface TrashEntry {
  trash_id: string;
  job_id: string;
  suite_key: string;
  display_name: string;
  original_category: string;
  original_paths: string[];
  size_bytes: number;
  deleted_at: string;
}

export interface TrashIdPayload {
  trash_id: string;
}

export interface PathPayload {
  path: string;
}

// ── C. Module 2: Dependency Graph & SMAPI Log Doctor ─────────────────────

export interface DepGraphNode {
  id: string;
  suite_key: string | null;
  display_name: string;
  category: string | null;
  enabled: boolean;
  installed: boolean;
  version: string | null;
  priority_tier: PriorityTier | null;
  nexus_url: string | null;
  in_degree: number;
  out_degree: number;
}

export interface DepGraphEdge {
  from_id: string;
  to_id: string;
  is_required: boolean;
  is_content_pack_for: boolean;
  minimum_version: string | null;
  status: "ok" | "missing" | "disabled" | "outdated";
}

export interface DependencyIssue {
  issue_type:
    | "missing_required"
    | "disabled_required"
    | "outdated_dep"
    | "duplicate_unique_id"
    | "broken_manifest"
    | "unmet_minimum_api"
    | "orphan_translation";
  severity: "error" | "warning";
  suite_key: string | null;
  unique_id: string;
  mod_name: string;
  target_id: string | null;
  message: string;
  suggested_url: string | null;
}

export interface DependencyGraphResponse {
  nodes: DepGraphNode[];
  edges: DepGraphEdge[];
  issues: DependencyIssue[];
}

export interface SmapiLogFileSummary {
  filename: string;
  path: string;
  modified_at: string;
  size_bytes: number;
  is_latest: boolean;
}

export interface SmapiLogRequest {
  log_path?: string | null;
}

export interface SmapiLogEntry {
  line_number: number;
  timestamp: string | null;
  level: "error" | "warn" | "alert";
  source: string;
  message: string;
  matched_suite_key: string | null;
  matched_suite_name: string | null;
  zh_hint: string | null;
}

export interface SmapiSkippedMod {
  name: string;
  reason: string;
  matched_suite_key: string | null;
  zh_hint: string | null;
}

export interface SmapiLoadTiming {
  mod_name: string;
  load_ms: number;
  matched_suite_key: string | null;
  category: string | null;
}

export interface SmapiLogReport {
  log_path: string;
  modified_at: string | null;
  game_version: string | null;
  smapi_version: string | null;
  loaded_mod_count: number;
  content_pack_count: number;
  total_load_ms: number | null;
  error_count: number;
  warn_count: number;
  alert_count: number;
  skipped_count: number;
  errors: SmapiLogEntry[];
  warnings: SmapiLogEntry[];
  alerts: SmapiLogEntry[];
  skipped_mods: SmapiSkippedMod[];
  load_times_top: SmapiLoadTiming[];
  /** V1.3: 规则库归并后的问题清单（同一问题多次出现合并计数） */
  issues: SmapiLogIssue[];
  /** V1.6 Q 节：从启动到标题画面真正就绪的 8 阶段耗时拆分与慢模组高置信度归因 */
  boot_timing?: BootTimingBreakdown | null;
}

export type LogFixKind =
  | "enable_dependency"
  | "install_dependency"
  | "update_mod"
  | "update_smapi"
  | "update_game"
  | "disable_duplicate"
  | "disable_conflict"
  | "open_config"
  | "view_compat"
  | "reinstall_mod"
  | "remove_mod"
  | "open_mod";

export interface SmapiLogIssue {
  rule_id: string;
  severity: "error" | "warning" | "info";
  title_zh: string;
  what_zh: string;
  cause_zh: string;
  fix_zh: string;
  fix_kind: LogFixKind;
  /** 修法按钮作用的套件（要启用的前置、要停用的重复项等） */
  fix_suite_keys: string[];
  suite_keys: string[];
  mod_names: string[];
  target_ids: string[];
  count: number;
  line_numbers: number[];
  sample: string;
}

export interface UploadSmapiLogRequest {
  log_path?: string | null;
  /** 必须为 true：只在玩家点击并二次确认后上传 */
  confirmed: boolean;
  /** 默认 true：上传前把日志里的电脑用户名替换成 <用户名> */
  redact_username?: boolean;
}

export interface UploadSmapiLogResponse {
  url: string;
  redacted: boolean;
  size_bytes: number;
  retention_note: string;
}

// ── D. Module 3: Profiles, Saves & Launcher ──────────────────────────────

export interface ModProfile {
  id: string;
  name: string;
  description: string;
  color: string;
  bound_save_folder: string | null;
  enabled_count: number;
  disabled_count: number;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateProfileRequest {
  name: string;
  description: string;
  color?: string | null;
  bound_save_folder?: string | null;
  clone_from_profile_id?: string | null;
}

export interface UpdateProfileRequest {
  profile_id: string;
  name?: string | null;
  description?: string | null;
  color?: string | null;
  bound_save_folder?: string | null;
  recapture_current_state?: boolean;
}

export interface ProfileIdPayload {
  profile_id: string;
}

export interface SwitchProfileRequest {
  profile_id: string;
  dry_run?: boolean;
}

export interface ProfileSwitchReport {
  profile_id: string;
  profile_name: string;
  job_id: string | null;
  enabled_count: number;
  disabled_count: number;
  unchanged_count: number;
  missing_components: string[];
  npc_look_cleaned_choices?: NpcLookCleanedChoice[];
  /** V1.5 F1：切换到目标方案将被停用的模组里会往存档里加东西的清单 */
  save_content_risks?: SaveContentRiskItem[];
  /** V1.5 F1：切换前当前激活方案绑定的存档文件夹 */
  active_bound_save_folder?: string | null;
  /** V1.5 F1：切换前当前激活方案绑定存档的农场名 */
  active_bound_save_farm_name?: string | null;
}

export interface SaveGameInfo {
  folder_name: string;
  path: string;
  farm_name: string;
  farmer_name: string;
  days_played: number | null;
  game_version: string | null;
  size_bytes: number;
  last_played_at: string;
  backup_count: number;
  bound_profile_ids: string[];
  /** V1.5 F3：与 bound_profile_ids 对应的已绑定玩法方案名称列表 */
  bound_profile_names?: string[];
}

export interface BackupSaveRequest {
  save_folder: string;
  label?: string | null;
}

export interface OptionalSaveFolderPayload {
  save_folder?: string | null;
}

export interface SaveBackupRecord {
  backup_id: string;
  save_folder: string;
  farm_name: string;
  label: string;
  archive_path: string;
  size_bytes: number;
  created_at: string;
}

export interface SaveBackupIdPayload {
  backup_id: string;
}

export interface LaunchGameRequest {
  backup_bound_save: boolean;
  save_folder_override?: string | null;
  extra_args?: string | null;
  /** V1.5 F2：玩家在版本变化检查框里点击「仍然启动」或「先备份全部存档再启动」时传 true */
  acknowledge_version_change?: boolean;
  /** V1.5 F2：为 true 时在启动前将全部存档各打一份备份 */
  backup_all_saves?: boolean;
}

export interface LaunchGameResult {
  launched: boolean;
  pid: number | null;
  backup_created: SaveBackupRecord | null;
  warning: string | null;
  /** V1.5 F2：backup_all_saves 为 true 时批量创建的存档备份记录 */
  backups_created?: SaveBackupRecord[];
  /** V1.5 F2：检测到游戏或 SMAPI DLL 指纹变化且尚未确认时返回（此时 launched 为 false） */
  version_change?: VersionChangeCheck | null;
}

// ── E. Module 5: Dual-Track Updates, Staging, i18n Workshop & Vault ──────

export interface DeferSuiteRequest {
  suite_key: string;
  deferred: boolean;
}

export interface QueueTranslationLink {
  pairing_id: number;
  name: string;
  source_type: SourceType;
  source_id: string;
  installed_version: string | null;
  latest_version: string | null;
  file_id: number | null;
  url: string;
  direct_file_url: string | null;
  /** V1.2: 汉化包对应本次本体更新的配套说明（如“汉化已适配 1.15.12”） */
  changelog_note?: string | null;
  /** 已安装对应的远端文件 ID */
  installed_file_id?: number | null;
  /** 该汉化配对当前是否需要更新 */
  has_update?: boolean;
  /** N 网未找到可自动下载文件时为 true，前端需明确提示手动选文件 */
  needs_manual_file_selection?: boolean;
  /** 需手动选文件时的中文原因说明 */
  manual_selection_reason?: string | null;
  /** 该汉化条目的下载进度状态 */
  download_status?: QueueDownloadStatus;
}

export interface QueueItem {
  suite_key: string;
  display_name: string;
  category: string;
  priority_tier: PriorityTier;
  installed_version: string;
  latest_version: string | null;
  dual_track_status: DualTrackStatus;
  direct_cn_risk: boolean;
  deferred_until_translation: boolean;
  auto_download_via: "github" | "nexus_premium" | "nxm_manual" | null;
  nexus_mod_id: string | null;
  base_file_id: number | null;
  base_url: string | null;
  base_direct_file_url: string | null;
  translation_links: QueueTranslationLink[];
  /** V1.2: 已缓存的本次更新日志（按版本分组，新 → 旧） */
  changelog_entries?: ChangelogVersionBlock[];
  /** V1.2: 已缓存的中文译文（多行，每行一条要点） */
  changelog_zh?: string | null;
  changelog_source?: "nexus_graphql" | "github_release" | "nexus_rest" | string | null;
  /** V1.3: official 作者发布的新版；unofficial 只有他人制作的非官方修复版（不自动下载） */
  update_kind: "official" | "unofficial";
  unofficial_url: string | null;
  unofficial_version: string | null;
  /** 队列整行聚合下载进度状态 */
  download_status?: QueueDownloadStatus;
  /** 本体文件的下载进度状态 */
  base_download_status?: QueueDownloadStatus;
}

export interface QueueGroup {
  priority_tier: PriorityTier;
  items: QueueItem[];
}

export interface UpdateQueueResponse {
  items: QueueItem[];
  total: number;
  groups: QueueGroup[];
  /** 未暂缓的可立即更新数量 */
  active_total?: number;
  /** 已暂缓的数量 */
  deferred_total?: number;
}

export interface PairingCandidate {
  source_type: SourceType;
  source_id: string;
  translation_kind: TranslationKind;
  name: string;
  version: string | null;
  author: string;
  summary: string;
  endorsements: number;
  updated_at: string | null;
  url: string;
  match_reason: string;
  confidence: number;
}

export interface DiscoverPairingsResponse {
  suite_key: string;
  candidates: PairingCandidate[];
}

export interface BatchDiscoverRequest {
  suite_keys?: string[] | null;
  only_unpaired_overlay: boolean;
  limit: number;
}

export interface BatchDiscoverItem {
  suite_key: string;
  display_name: string;
  top_candidate: PairingCandidate | null;
  candidates_count: number;
}

export interface BatchDiscoverResponse {
  job_id: string;
  processed: number;
  discovered: number;
  items: BatchDiscoverItem[];
}

export interface SavePairingRequest {
  suite_key: string;
  translation_kind: TranslationKind;
  source_type: SourceType;
  source_id: string;
  translation_unique_id?: string | null;
  translation_name: string;
  translation_url: string;
  installed_version?: string | null;
  notes?: string | null;
  /** 可选传入已确认的已装文件 ID */
  installed_file_id?: number | null;
  /** 是否由用户显式确认了已装版本（默认 false，防止把 Nexus 模组页版本误当已装版本） */
  confirm_installed_version?: boolean;
}

export interface PairingIdPayload {
  pairing_id: number;
}

export interface ImportPairingsRequest {
  json_content: string;
}

export interface ImportPairingsResponse {
  imported: number;
  updated: number;
}

export interface AutoGithubDownloadRequest {
  suite_keys?: string[] | null;
  auto_stage: boolean;
}

export interface NexusDownloadTarget {
  nexus_mod_id: string;
  file_id: number;
  role: "base" | "translation";
  suite_key: string;
}

export interface NexusPremiumDownloadRequest {
  items: NexusDownloadTarget[];
}

export interface DownloadBatchResult {
  job_id: string;
  succeeded: number;
  failed: number;
  staged_items: StagingItem[];
  errors: string[];
  /** 同源已装且仍为最新而被跳过的数量 */
  skipped?: number;
}

export interface NxmIngestRequest {
  nxm_url: string;
}

export interface NxmStatus {
  registered: boolean;
  command: string | null;
  message: string;
}

export interface StagingItem {
  stage_id: string;
  filename: string;
  source_path: string;
  size_bytes: number;
  role: StagingRole;
  order_index: number;
  matched_suite_key: string | null;
  matched_suite_name: string | null;
  target_category: string | null;
  detected_version: string | null;
  manifests_found: string[];
  zh_files_found: string[];
  nested_flattened: boolean;
  direct_cn_warning: boolean;
  target_dirs: string[];
  status: "ready" | "needs_review" | "installed" | "error";
  conflict_note: string | null;
  /** 持久化来源键（如 nexus:28436:175890） */
  source_key?: string | null;
  /** 同源关联的全部套件键列表 */
  linked_suite_keys?: string[];
  /** 多目标汉化合集包的逐目录匹配结果 */
  sub_targets?: StagingSubTarget[];
  /** V1.5：无 manifest 纯图片包识别为 Portraiture 立绘包时的详情与确认态 */
  portraiture_pack?: StagingPortraiturePack | null;
}

export interface PortraitureRenamePreview {
  /** 压缩包内原始相对路径 */
  from_rel_path: string;
  /** 自动规范化后的目标文件名（小写扩展名 + 标准 NPC 内部名大小写） */
  to_filename: string;
  /** 修正原因中文说明 */
  reason: string;
}

export interface PortraitureSubFolderPlan {
  /** 子包标识（单文件夹包固定为 "default"） */
  sub_id: string;
  /** 压缩包内来源子目录（根目录散图为空串） */
  source_subdir: string;
  /** 目标文件夹名（落点为 Mods/<Portraiture>/Portraits/<target_folder>/） */
  target_folder: string;
  /** 是否勾选安装 */
  selected: boolean;
  /** 本地目标文件夹是否已存在 */
  already_exists: boolean;
  /** 匹配到的有效立绘图片数量 */
  valid_image_count: number;
  /** 匹配到的已知 NPC 内部名列表（去重排序） */
  matched_npcs: string[];
  /** 代表性单格像素边长（如 256 表示 512 宽高清立绘，64 表示 128 宽普通分辨率） */
  sample_tile_size: number | null;
  /** 安装时将自动执行的文件名大小写/扩展名修正列表 */
  planned_renames: PortraitureRenamePreview[];
  /** 将被跳过的说明/预览杂项文件数 */
  ignored_file_count: number;
}

export interface StagingPortraiturePack {
  /** 特征综合打分（0~100，>= 60 识别为 Portraiture 立绘包候选） */
  confidence_score: number;
  /** 命中特征的中文理由列表 */
  reasons: string[];
  /** 依赖缺失或潜在误判风险提示列表 */
  warnings: string[];
  /** 本机当前是否已安装 Portraiture 本体 */
  portraiture_installed: boolean;
  /** 本机 Portraiture 本体当前是否处于启用态 */
  portraiture_enabled: boolean;
  /** Portraiture 本体在 Mods/ 下的相对路径（未安装时默认为 "Portraiture"） */
  portraiture_rel_path: string;
  /** 玩家是否已在暂存区点击确认（未确认前 StagingItem.status 保持 "needs_review"） */
  confirmed: boolean;
  /** 未安装 Portraiture 时，玩家是否确认仍然直接放入 Mods/Portraiture/Portraits/ */
  allow_without_portraiture: boolean;
  /** 计划安装的文件夹列表 */
  folders: PortraitureSubFolderPlan[];
}

export interface StagingListResponse {
  watch_dir: string;
  watch_enabled: boolean;
  items: StagingItem[];
}

export interface StagePathsRequest {
  paths: string[];
  default_category?: string | null;
}

export interface ScanFolderRequest {
  folder?: string | null;
  days: number;
}

export interface UpdateStagingRequest {
  stage_id: string;
  role?: StagingRole | null;
  matched_suite_key?: string | null;
  target_category?: string | null;
  /** 按 sub_id 更新合集包子目标勾选态 */
  sub_target_selections?: Record<string, boolean> | null;
  /** 按 sub_id 手动指定无法唯一匹配子目标的本地组件 rel_path */
  sub_target_overrides?: Record<string, string> | null;
  /** V1.5：确认（true）或撤销确认（false）按 Portraiture 散图立绘包安装 */
  confirm_portraiture_pack?: boolean | null;
  /** V1.5：按 sub_id 自定义修改 Portraiture 目标文件夹名 */
  portraiture_folder_names?: Record<string, string> | null;
  /** V1.5：按 sub_id 勾选或取消并列可选立绘子文件夹 */
  portraiture_folder_selections?: Record<string, boolean> | null;
  /** V1.5：本机未安装 Portraiture 时，玩家确认仍然放入 Mods/Portraiture/Portraits/ */
  allow_without_portraiture?: boolean | null;
}

export interface StageIdPayload {
  stage_id: string;
}

export interface ApplyStagingRequest {
  stage_ids: string[];
  dry_run: boolean;
  allow_direct_cn_overwrite: boolean;
  i18n_strategy: I18nStrategy;
}

export interface InstallActionResult {
  stage_id: string;
  filename: string;
  role: StagingRole;
  target_dirs: string[];
  status: "installed" | "dry_run" | "blocked" | "error";
  preserved_configs: number;
  merged_i18n_keys: number;
  message: string;
  /** merge_missing 保留本地中文时，新版措辞不同但未采用的条数 */
  skipped_wording_diff_count?: number;
  /** 新版措辞不同但未采用的词条明细 */
  wording_diffs?: I18nWordingDiffItem[];
}

export interface InstallJobReport {
  job_id: string;
  dry_run: boolean;
  installed_count: number;
  blocked_count: number;
  error_count: number;
  backup_path: string | null;
  results: InstallActionResult[];
  /** 本次安装任务中新版措辞不同但未采用的总条数 */
  skipped_wording_diff_count?: number;
  npc_look_cleaned_choices?: NpcLookCleanedChoice[];
}

export interface VaultSnapshotRequest {
  label: string;
}

export interface VaultSnapshotSummary {
  snapshot_id: string;
  label: string;
  source: "manager_vault" | "sdvmodtool_legacy";
  mod_count: number;
  file_count: number;
  size_bytes: number;
  created_at: string;
  path: string;
}

export interface I18nEntryDiff {
  key: string;
  en_value: string;
  zh_value: string | null;
  status: "translated" | "missing" | "changed_en";
}

export interface I18nComponentDiff {
  unique_id: string;
  component_name: string;
  rel_path: string;
  file: string;
  zh_file: string;
  missing_keys: number;
  changed_en_keys: number;
  preserved_keys: number;
  total_keys: number;
  coverage_pct: number;
  entries: I18nEntryDiff[];
}

export interface I18nDiffResponse {
  suite_key: string;
  display_name: string;
  components: I18nComponentDiff[];
}

export interface UpdateI18nEntryRequest {
  unique_id: string;
  file: string;
  key: string;
  value: string;
}

export interface TranslateI18nRequest {
  suite_keys: string[];
  engine: "auto" | "openai_compatible" | "ollama" | "mymemory";
  mode: "fill_missing" | "refresh_changed";
  dry_run: boolean;
  max_keys: number;
}

export interface TranslatedPreviewItem {
  unique_id: string;
  file: string;
  key: string;
  en_value: string;
  old_zh: string | null;
  new_zh: string;
}

export interface TranslateI18nResponse {
  job_id: string;
  dry_run: boolean;
  engine_used: string;
  translated_count: number;
  items: TranslatedPreviewItem[];
}

export interface JobRecord {
  job_id: string;
  job_type:
    | "install"
    | "toggle"
    | "move_category"
    | "uninstall"
    | "restore_trash"
    | "switch_profile"
    | "translate"
    | "rollback"
    | "bisect"
    | "bisect_restore";
  summary: string;
  affected_count: number;
  status: "completed" | "partial" | "rolled_back" | "failed";
  can_rollback: boolean;
  duration_ms: number;
  created_at: string;
  details_json: string | null;
}

export interface JobIdPayload {
  job_id: string;
}

export interface JobReport {
  job_id: string;
  status: string;
  affected_count: number;
  message: string;
  orphan_translations?: ModSuite[];
  npc_look_cleaned_choices?: NpcLookCleanedChoice[];
  /** V1.5 F1：卸载预览标记 */
  dry_run?: boolean;
  /** V1.5 F1：卸载目标及连带失效模组中会往存档里加东西的清单 */
  save_content_risks?: SaveContentRiskItem[];
}

// ── F. Portable Settings ─────────────────────────────────────────────────

export interface SettingsPublic {
  game_dir: string;
  mods_dir: string;
  saves_dir: string;
  downloads_dir: string;
  watch_downloads: boolean;
  seven_zip_path: string;
  has_nexus_api_key: boolean;
  nexus_account_mode: "free" | "premium";
  has_github_token: boolean;
  llm_base_url: string;
  llm_model: string;
  has_llm_api_key: boolean;
  ollama_base_url: string;
  ollama_model: string;
  default_i18n_strategy: I18nStrategy;
  preserve_config_json: boolean;
  auto_backup_save_on_launch: boolean;
  launch_args: string;
  default_new_mod_category: string;
  /** 收到 N 网 nxm:// 下载后，能确定的更新/汉化是否自动安装（默认关闭） */
  auto_install_nxm_ready?: boolean;
  /** 启动时是否自动检查管家新版本（默认开启；关闭后启动不再自动检查，手动检查照常可用） */
  auto_check_app_update: boolean;
}

export interface UpdateSettingsRequest {
  game_dir?: string | null;
  mods_dir?: string | null;
  saves_dir?: string | null;
  downloads_dir?: string | null;
  watch_downloads?: boolean | null;
  seven_zip_path?: string | null;
  nexus_api_key?: string | null;
  github_token?: string | null;
  llm_base_url?: string | null;
  llm_model?: string | null;
  llm_api_key?: string | null;
  ollama_base_url?: string | null;
  ollama_model?: string | null;
  default_i18n_strategy?: I18nStrategy | null;
  preserve_config_json?: boolean | null;
  auto_backup_save_on_launch?: boolean | null;
  launch_args?: string | null;
  default_new_mod_category?: string | null;
  /** 收到 N 网 nxm:// 下载后自动安装确定项开关 */
  auto_install_nxm_ready?: boolean | null;
  /** 启动时自动检查管家新版本开关（默认 true） */
  auto_check_app_update?: boolean | null;
}


// ── G. Exclusive Option Groups (N-choose-1, e.g. Farm Maps) & Playthrough Wizard ──
export interface ExclusiveGroup {
  id: string;
  name: string;
  description: string;
  icon: "map" | "sparkles" | "home" | "palette" | "layers" | string;
  allow_none: boolean;
  is_builtin: boolean;
  member_suite_keys: string[];
  active_suite_key: string | null;
  conflict_suite_keys: string[];
}

export interface SaveExclusiveGroupRequest {
  id?: string | null;
  name: string;
  description: string;
  icon: string;
  allow_none: boolean;
  member_suite_keys: string[];
}

export interface ExclusiveGroupIdPayload {
  group_id: string;
}

export interface SelectExclusiveOptionRequest {
  group_id: string;
  selected_suite_key: string | null;
  dry_run?: boolean;
}

export interface ExclusiveSelectResult {
  group_id: string;
  selected_suite_key: string | null;
  job_id: string | null;
  enabled_suite_keys: string[];
  disabled_suite_keys: string[];
  npc_look_cleaned_choices?: NpcLookCleanedChoice[];
  /** V1.5 F1：互斥切换（dry_run 预览）将被停用的模组里会往存档里加东西的清单 */
  save_content_risks?: SaveContentRiskItem[];
}

export interface SuggestExclusiveRequest {
  preset_kind: "farm_map" | "greenhouse" | "interior" | "ui_theme" | "recolor" | "portrait" | "building";
}

export interface ExclusiveCandidate {
  suite_key: string;
  display_name: string;
  category: string;
  reason: string;
  confidence: number;
}

export interface CreatePlaythroughRequest {
  name: string;
  description: string;
  color?: string | null;
  bound_save_folder?: string | null;
  clone_from_profile_id?: string | null;
  exclusive_selections: Record<string, string | null>;
  activate_now: boolean;
}

export interface PlaythroughCreateResult {
  profile: ModProfile;
  switch_report: ProfileSwitchReport | null;
}

// ── H. Mod Avatars / Cover Thumbnails ─────────────────────────────────────

export interface SuiteKeysPayload {
  suite_keys: string[];
}

export interface SetSuiteAvatarRequest {
  suite_key: string;
  source_path: string | null;
}

export interface AvatarResult {
  suite_key: string;
  data_url: string | null;
  source: "custom" | "local_mod_image" | "cached_nexus" | "none" | string;
}

export interface SyncThumbnailsRequest {
  suite_keys?: string[] | null;
  download_local_cache: boolean;
}

export interface SyncThumbnailsResult {
  job_id: string;
  fetched_urls: number;
  downloaded_files: number;
  failed: number;
}

// ── I. Visual Mod config.json Editor (Promoted to V1.0) ───────────────────

export interface ConfigFieldItem {
  key: string;
  value: unknown;
  value_type: "boolean" | "number" | "string" | "array" | "object" | "null" | string;
  label_zh: string | null;
  desc_zh: string | null;
}

export interface ModConfigFile {
  unique_id: string;
  component_name: string;
  rel_path: string;
  config_path: string;
  exists: boolean;
  has_backup: boolean;
  raw_json: string;
  fields: ConfigFieldItem[];
}

export interface SuiteConfigsResponse {
  suite_key: string;
  display_name: string;
  configs: ModConfigFile[];
}

export interface SaveModConfigRequest {
  unique_id: string;
  entries?: Record<string, unknown> | null;
  raw_json?: string | null;
}

export interface UniqueIdPayload {
  unique_id: string;
}

// ── J. V1.1 Aesthetic Asset Preview & Side-by-Side Style Comparison ───────
export interface PreviewAssetsRequest {
  suite_key: string;
  max_items?: number | null;
}

export interface PreviewAssetGroup {
  name: string;
  count: number;
}

export interface PreviewAssetItem {
  asset_id: string;
  rel_path: string;
  label: string;
  group: string;
  width: number;
  height: number;
  is_portrait_sheet: boolean;
  is_pixel_art: boolean;
  size_bytes: number;
}

export interface SuitePreviewResponse {
  suite_key: string;
  display_name: string;
  preview_kind: "portrait" | "building_at" | "fashion_sense" | "ui_sprite" | "map_cover" | "mixed" | string;
  cover_url: string | null;
  local_cover_data_url: string | null;
  total_png_count: number;
  groups: PreviewAssetGroup[];
  items: PreviewAssetItem[];
}

export interface ReadPreviewImagesRequest {
  suite_key: string;
  asset_ids: string[];
}

export interface CompareSampleTile {
  subject: string;
  asset_id: string;
  data_url: string;
  width: number;
  height: number;
  is_portrait_sheet: boolean;
  is_pixel_art: boolean;
}

export interface ExclusiveCompareMember {
  suite_key: string;
  display_name: string;
  category: string;
  enabled: boolean;
  cover_url: string | null;
  local_cover_data_url: string | null;
  total_png_count: number;
  samples: CompareSampleTile[];
}

export interface ExclusiveComparisonResponse {
  group_id: string;
  group_name: string;
  compare_mode: "portrait_matrix" | "cover_cards" | string;
  shared_subjects: string[];
  members: ExclusiveCompareMember[];
}

// ── K. V1.1 Beginner Guide, Personal Notes & Global Hotkey Radar ──────────
export interface SuiteGuideRequest {
  suite_key: string;
  fetch_remote_summary?: boolean;
}

export interface ModHotkeyItem {
  unique_id: string;
  component_name: string;
  config_key: string;
  binding: string;
  normalized_binding: string;
  label_zh: string | null;
  is_unbound: boolean;
  conflict_with: string[];
}

export interface SuiteGuideResponse {
  suite_key: string;
  display_name: string;
  author: string;
  installed_version: string;
  manifest_description: string;
  nexus_summary: string | null;
  readme_filename: string | null;
  readme_excerpt: string | null;
  user_note: string;
  beginner_tips: string[];
  hotkeys: ModHotkeyItem[];
  /** V1.2: 中文功能简介及其来源 */
  summary_zh?: string | null;
  summary_zh_source?: "manifest_cn" | "translated" | "user" | string | null;
}

export interface SaveSuiteNoteRequest {
  suite_key: string;
  note: string;
}

export interface GlobalHotkeyEntry {
  suite_key: string;
  display_name: string;
  category: string;
  enabled: boolean;
  unique_id: string;
  component_name: string;
  config_key: string;
  binding: string;
  normalized_binding: string;
  label_zh: string | null;
  has_conflict: boolean;
}

export interface HotkeyConflictGroup {
  normalized_binding: string;
  display_binding: string;
  entries: GlobalHotkeyEntry[];
}

export interface GlobalHotkeysResponse {
  total_hotkeys: number;
  enabled_hotkeys: number;
  conflict_count: number;
  items: GlobalHotkeyEntry[];
  conflicts: HotkeyConflictGroup[];
}

// ── L. V1.1.1 Online Nexus Search & Bundled Base+Translation Install ──────
export interface NexusSearchRequest {
  query: string;
  sort?: "endorsements" | "downloads" | "updated" | null;
  page?: number | null;
  page_size?: number | null;
}

export interface NexusSearchResultItem {
  mod_id: string;
  name: string;
  summary: string;
  version: string | null;
  author: string;
  endorsements: number;
  downloads: number;
  updated_at: string | null;
  thumbnail_url: string | null;
  picture_url: string | null;
  url: string;
  installed_suite_key: string | null;
  installed_version: string | null;
}

export interface NexusSearchResponse {
  query: string;
  is_id_lookup: boolean;
  total_count: number;
  page: number;
  page_size: number;
  items: NexusSearchResultItem[];
}

export interface NexusModIdPayload {
  mod_id: string;
}

export interface NexusFileOption {
  file_id: number;
  name: string;
  version: string | null;
  category: string;
  size_kb: number | null;
  uploaded_at: string | null;
  direct_file_url: string;
  is_recommended: boolean;
}

export interface NexusTranslationOption {
  mod_id: string;
  name: string;
  version: string | null;
  author: string;
  summary: string;
  endorsements: number;
  updated_at: string | null;
  url: string;
  match_reason: string;
  confidence: number;
  recommended_file_id: number | null;
  recommended_file_name: string | null;
  direct_file_url: string | null;
}

export interface NexusModBundleResponse {
  mod_info: NexusSearchResultItem;
  files: NexusFileOption[];
  recommended_file_id: number | null;
  chinese_translations: NexusTranslationOption[];
  nexus_account_mode: "free" | "premium" | string;
  nxm_registered: boolean;
}

export interface InstallNexusBundleRequest {
  base_mod_id: string;
  base_file_id: number;
  base_name: string;
  translation_mod_id?: string | null;
  translation_file_id?: number | null;
  translation_name?: string | null;
  translation_kind?: "nexus_overlay" | "standalone_mod" | string | null;
  target_category: string;
  auto_install: boolean;
  auto_save_pairing: boolean;
  i18n_strategy?: I18nStrategy | null;
}

export interface InstallNexusBundleResponse {
  mode: "premium_auto" | "free_nxm_guided" | string;
  message: string;
  staged_items: StagingItem[];
  install_report: InstallJobReport | null;
  pairing_saved: boolean;
  nxm_urls_to_open: string[];
}

// ── M. V1.2 Batch Summary Sync, Chinese Translation & Update Changelogs ───
export interface SyncSummariesRequest {
  suite_keys?: string[] | null;
  force?: boolean;
  include_thumbnails?: boolean;
}

export interface SyncSummariesResult {
  job_id: string;
  total_targets: number;
  fetched_count: number;
  skipped_cached: number;
  failed: number;
}

export interface TranslateSummariesRequest {
  suite_keys?: string[] | null;
  engine?: "auto" | "openai_compatible" | "ollama" | "mymemory" | string;
  force?: boolean;
  limit?: number | null;
}

export interface TranslateSummariesResult {
  job_id: string;
  engine_used: string;
  translated_count: number;
  skipped_already_cn: number;
  remaining_untranslated: number;
  failed: number;
  errors: string[];
}

export interface SaveSuiteSummaryZhRequest {
  suite_key: string;
  summary_zh: string;
}

export interface ChangelogVersionBlock {
  version: string;
  uploaded_at: string | null;
  bullets: string[];
  raw_text: string;
}

export interface FetchChangelogRequest {
  suite_key: string;
  force_refresh?: boolean;
}

export interface SuiteChangelogResponse {
  suite_key: string;
  display_name: string;
  installed_version: string;
  latest_version: string | null;
  source: "nexus_graphql" | "github_release" | "nexus_rest" | string | null;
  entries: ChangelogVersionBlock[];
  summary_zh: string | null;
  fetched_at: string | null;
}

export interface TranslateChangelogRequest {
  suite_key: string;
  engine?: "auto" | "openai_compatible" | "ollama" | "mymemory" | string;
  force?: boolean;
}

// ── N. V1.3 SMAPI 官方兼容状态 · 缺前置一键装 ──

/** 以 SMAPI 源码 ModCompatibilityStatus 为准 */
export type CompatStatus = "ok" | "optional" | "workaround" | "unofficial" | "broken" | "abandoned" | "obsolete" | "unknown";

export interface CompatLink {
  label: string;
  url: string;
  kind: "unofficial" | "alternative" | "page";
}

export interface SmapiCompat {
  status: CompatStatus;
  /** smapi.io 兼容说明原文 */
  summary: string | null;
  /** 缓存的中文译文 */
  summary_zh: string | null;
  /** 大白话说明（本地模板生成，始终有值） */
  explain_zh: string;
  broke_in: string | null;
  links: CompatLink[];
  unofficial_version: string | null;
  unofficial_url: string | null;
  suggested_is_unofficial: boolean;
  has_unofficial_update: boolean;
  /** broken / obsolete / abandoned */
  is_problem: boolean;
}

export interface TranslateCompatRequest {
  suite_keys?: string[] | null;
  engine?: "auto" | "openai_compatible" | "ollama" | "mymemory";
  force?: boolean;
}

export interface TranslateCompatResult {
  engine_used: string;
  translated_count: number;
  cached_count: number;
  failed: number;
  errors: string[];
}

export interface MissingDepItem {
  key: string;
  unique_id: string | null;
  name: string;
  reason: "missing" | "outdated" | "transitive";
  required_by: string[];
  required_by_keys: string[];
  minimum_version: string | null;
  installed_version: string | null;
  installed_suite_key: string | null;
  depth: number;
  found: boolean;
  not_found_reason: string | null;
  source: "nexus" | "github" | "other" | null;
  nexus_mod_id: string | null;
  file_id: number | null;
  file_name: string | null;
  github_repo: string | null;
  page_url: string | null;
  direct_file_url: string | null;
  latest_version: string | null;
  compat_status: CompatStatus;
  can_auto_install: boolean;
}

export interface MissingDepsResponse {
  items: MissingDepItem[];
  total: number;
  installable: number;
  not_found: number;
  nexus_account_mode: "free" | "premium" | string;
  nxm_registered: boolean;
  errors: string[];
}

export interface MissingDepTarget {
  key: string;
  name: string;
  nexus_mod_id: string | null;
  file_id: number | null;
  github_repo: string | null;
}

export interface InstallMissingDepsRequest {
  items: MissingDepTarget[];
  target_category: string;
}

export interface MissingDepInstallResult {
  key: string;
  name: string;
  status: "installed" | "open_page" | "failed";
  message: string;
  url: string | null;
}

export interface InstallMissingDepsResponse {
  mode: "premium_auto" | "free_nxm_guided" | "mixed";
  installed_count: number;
  failed_count: number;
  results: MissingDepInstallResult[];
  pages_to_open: MissingDepInstallResult[];
  /** V1.4（M8）：这一批装成的事务，正常只有一个；整批组装失败退回逐项装时有多个。用 `rollback_jobs` 一起撤掉 */
  job_ids?: string[];
  /** 整批只有一个事务时就是它 */
  job_id?: string | null;
}

// ── N. 更新流修复、多目标汉化合集、词条措辞采用与批量一键更新 ─────────────

export type QueueDownloadStatus =
  | "idle"
  | "waiting_browser"
  | "downloading"
  | "ready"
  | "installed";

export type SubTargetMatchStatus =
  | "matched"
  | "skipped_not_installed"
  | "skipped_other_pairing"
  | "skipped_identical"
  | "ambiguous"
  /** 拿不准装到哪的子项，玩家选择不装 */
  | "skipped_by_user"
  /** 本地同一独立汉化的版本更新，合集里的是旧版（默认不勾） */
  | "skipped_older"
  /** 本地没有、也无法确认本体已装的新增独立汉化（默认不勾） */
  | "new_standalone";

export interface StagingSubTarget {
  sub_id: string;
  source_rel: string;
  label: string;
  kind: "overlay_zh" | "standalone_mod" | string;
  matched_suite_key: string | null;
  matched_suite_name: string | null;
  target_rel_path: string | null;
  match_status: SubTargetMatchStatus | string;
  selected: boolean;
  diff_summary: string | null;
  added_keys: number;
  wording_diff_keys: number;
  local_extra_keys: number;
  note: string | null;
}

export interface I18nWordingDiffItem {
  suite_key: string | null;
  suite_name: string | null;
  unique_id: string;
  rel_path: string;
  file: string;
  key: string;
  en_value: string | null;
  kept_zh: string;
  new_zh: string;
}

export interface AdoptWordingEntry {
  unique_id: string;
  file: string;
  key: string;
  new_zh: string;
}

export interface AdoptI18nWordingRequest {
  job_id?: string | null;
  unique_id?: string | null;
  keys?: string[] | null;
  entries?: AdoptWordingEntry[];
}

export interface AdoptI18nWordingResult {
  job_id: string;
  adopted_count: number;
  affected_files: string[];
  message: string;
}

export interface MarkStagingPairingsRequest {
  stage_id: string;
  remove_stage?: boolean;
}

export interface MarkStagingPairingsResult {
  stage_id: string;
  updated_count: number;
  updated_suite_keys: string[];
  removed_stage: boolean;
  message: string;
}

export interface ApplyUpdatesBatchRequest {
  suite_keys?: string[] | null;
  download_only?: boolean;
  i18n_strategy?: I18nStrategy | null;
}

export type PendingReviewReasonCode =
  | "needs_review"
  | "direct_cn_warning"
  | "sub_target_conflict"
  | "manual_file_selection"
  | "game_running"
  | "free_account_manual"
  | "download_error"
  | "install_error";

export interface PendingReviewSummary {
  stage_id: string | null;
  suite_key: string | null;
  display_name: string;
  reason_code: PendingReviewReasonCode | string;
  reason: string;
  url: string | null;
}

export interface ApplyUpdatesBatchResponse {
  batch_id: string;
  summary: string;
  game_running_download_only: boolean;
  downloaded_count: number;
  skipped_already_installed: number;
  download_failed_count: number;
  auto_installed_count: number;
  install_job_id: string | null;
  /** 整批组装失败退回逐项安装时，每个成功项各自的事务 ID */
  install_job_ids?: string[];
  install_report: InstallJobReport | null;
  pending_items: PendingReviewSummary[];
  pending_stages: StagingItem[];
  errors: string[];
  overview: OverviewResponse;
}

export interface QueueDownloadTrackRequest {
  source_type: string;
  source_id: string;
  file_id?: number | null;
  suite_key?: string | null;
  status?: "waiting_browser" | "idle" | null;
}

// ── P. V1.3 NPC 图鉴与美化改动透视 ─────────────────────────────────────────

export type NpcEditKind =
  | "portrait"
  | "appearance"
  | "dialogue"
  | "schedule"
  | "character_data"
  | "gift_tastes"
  | "events"
  | string;

export interface NpcAvatarRef {
  /** "mod" | "vanilla" */
  source: "mod" | "vanilla" | string;
  /** source === "mod" 时所属套件 key（供 read_preview_images 按需读取） */
  suite_key: string | null;
  /** source === "mod" 时所属套件名称 */
  suite_name: string | null;
  /** source === "mod" 时相对于 Mods/ 的资源 ID（供 read_preview_images 按需读取） */
  asset_id: string | null;
  /** source === "vanilla"（原版 XNB 解码）或开发 Mock 时内联的 PNG/SVG Data URL */
  data_url: string | null;
  width: number;
  height: number;
  /** 是否为 2 列 × N 行立绘表情表（前端可复用 PortraitCrop 左上角 1:1 裁出默认表情） */
  is_portrait_sheet: boolean;
  is_pixel_art: boolean;
}

export interface NpcEditCounts {
  portrait: number;
  appearance: number;
  dialogue: number;
  schedule: number;
  character_data: number;
  gift_tastes: number;
  events: number;
}

export interface NpcSummaryCard {
  /** 规范化内部角色 ID（用于 get_npc_detail 查询，如 "Abigail"、"Sophia"、"AminaSBV"） */
  id: string;
  /** 主显示名（优先中文名，无中文则回落英文显示名） */
  display_name: string;
  /** 英文显示名 */
  name_en: string;
  /** 中文显示名（无汉化时为 null） */
  name_zh: string | null;
  /** 来源类型："vanilla" | "mod" */
  source: "vanilla" | "mod" | string;
  /** 模组新增角色的来源套件 key（原版为 null） */
  source_suite_key: string | null;
  /** 模组新增角色的来源模组名称（原版为 null） */
  source_suite_name: string | null;
  /** 来源本身是否处于启用态（原版恒为 true；仅由已停用模组新增的角色为 false） */
  source_enabled: boolean;
  /** 是否可送礼（原版不可送礼配角或 Data/Characters 标记不可社交/送礼的角色为 false） */
  can_receive_gifts: boolean;
  /** 卡片头像引用 */
  avatar: NpcAvatarRef | null;
  /** 已启用模组在各类别上的改动数 */
  counts: NpcEditCounts;
  /** 已停用模组在各类别上的改动数 */
  disabled_counts: NpcEditCounts;
  /** 是否存在同一资源被多个已启用模组同时 Load 的冲突 */
  has_conflict: boolean;
  /** 影响该 NPC 的已启用模组总数 */
  enabled_mod_count: number;
  /** 影响该 NPC 的已停用模组总数 */
  disabled_mod_count: number;
  /**
   * 剧情 / 幕后角色（图鉴默认不显示，不计入总人数和「模组新增」）：
   * story_actor = 只有立绘 / 行走图贴图，没有角色数据、日程、对话、礼物喜好；
   * hidden_npc = 有角色数据但不可社交、没有礼物喜好、显示名是占位。普通角色为 null
   */
  backstage_kind?: NpcBackstageKind | null;
}

export type NpcBackstageKind = "story_actor" | "hidden_npc";

export interface NpcListResponse {
  items: NpcSummaryCard[];
  total_active_npcs: number;
  vanilla_count: number;
  custom_active_count: number;
  custom_disabled_count: number;
  conflict_npc_count: number;
  /** 剧情 / 幕后角色数量（已从上面各项计数里排除） */
  backstage_count?: number;
  scan_ms: number;
  from_cache: boolean;
}

export interface NpcDetailRequest {
  npc_id: string;
}

export interface NpcModEditItem {
  suite_key: string;
  display_name: string;
  category: string;
  enabled: boolean;
  is_source_mod: boolean;
  actions: string[];
  targets: string[];
  summary: string;
  priority: string;
  is_conditional: boolean;
  condition_note: string | null;
  has_conflict: boolean;
  conflict_targets: string[];
  is_effective_winner: boolean;
  is_rough: boolean;
  preview_assets: PreviewAssetItem[];
}

export interface NpcEditCategoryGroup {
  kind: NpcEditKind;
  label_zh: string;
  is_rough: boolean;
  has_conflict: boolean;
  effective_suite_key: string | null;
  enabled_count: number;
  disabled_count: number;
  items: NpcModEditItem[];
}

export interface NpcDetailResponse {
  npc: NpcSummaryCard;
  /** 原版默认立绘 Data URL（仅原版角色且成功从 Content/Portraits/*.xnb 解码时提供） */
  vanilla_portrait_data_url: string | null;
  vanilla_portrait_width: number;
  vanilla_portrait_height: number;
  vanilla_is_portrait_sheet: boolean;
  groups: NpcEditCategoryGroup[];
}

// ── V1.4 批量撤销 · 闪退识别 · 闪退二分排查 ─────────────────────────────

export interface RollbackJobsRequest {
  job_ids: string[];
}

export interface RollbackJobsResult {
  /** 这次撤掉的（从晚到早） */
  rolled_back: string[];
  /** 之前已经撤销过、这次跳过的 */
  already_undone: string[];
  /** 撤到这一个时失败，后面的都没动 */
  failed_job_id: string | null;
  /** 失败原因 */
  message: string;
  /** 没撤成的（含失败的那个） */
  remaining: string[];
}

/** 一次游戏退出的判断 */
export interface GameExitVerdict {
  exit_id: string;
  kind: "normal" | "crash" | "uncertain";
  title_zh: string;
  reasons: string[];
  exit_code: number | null;
  exit_code_text: string | null;
  run_secs: number;
  launched_at: string;
  exited_at: string;
  crash_log_found: boolean;
  mods_loaded: boolean;
  /** 日志里最后几条报错 */
  excerpt: string[];
  log_snapshot: string | null;
  /** V1.5 F3：本次运行期间识别到的已读取存档文件夹名列表 */
  loaded_save_folders?: string[];
  /** V1.5 F3：若本次游玩了绑定其他方案的存档，退出时记录并带回的不一致提醒 */
  save_profile_mismatch?: SaveProfileMismatchNotice | null;
}

export type BisectSymptom = "launch_crash" | "save_crash" | "other";
export type BisectScope = "all" | "recent";

export interface BisectPreviewRequest {
  recent_days?: number | null;
}

export interface BisectPreview {
  all_count: number;
  recent_count: number;
  recent_days: number;
  recent_names: string[];
  default_scope: BisectScope;
  estimated_rounds_all: number;
  max_rounds_all: number;
  estimated_rounds_recent: number;
  max_rounds_recent: number;
  saves_count: number;
  builtin_names: string[];
}

export interface BisectStartRequest {
  symptom: BisectSymptom;
  scope: BisectScope;
  recent_days?: number | null;
}

export interface BisectAnswerRequest {
  /** bad 还出问题 / good 正常 / skip 说不准，这轮不算 / reapply 重新应用这一轮的启用状态 */
  answer: "bad" | "good" | "skip" | "reapply";
}

export interface BisectFinishRequest {
  mode: "restore" | "keep_suspects_disabled";
}

export interface BisectUnitView {
  suite_key: string;
  display_name: string;
  category: string;
  component_count: number;
}

export interface BisectRoundView {
  number: number;
  kind: "first_half" | "second_half" | "confirm";
  testing_count: number;
  answer: "bad" | "good" | "skip";
  verdict_kind: GameExitVerdict["kind"] | null;
  verdict_title: string | null;
}

export interface BisectSaveBackup {
  save_folder: string;
  farm_name: string;
  backup_id: string;
}

export interface BisectState {
  session_id: string;
  started_at: string;
  symptom: BisectSymptom;
  scope: BisectScope;
  recent_days: number | null;
  status: "testing" | "found" | "conflict" | "not_in_scope";
  round_number: number;
  round_kind: "first_half" | "second_half" | "confirm" | null;
  testing: BisectUnitView[];
  paused: BisectUnitView[];
  cascade_off_count: number;
  candidate_count: number;
  total_units: number;
  remaining_rounds_min: number;
  remaining_rounds_max: number;
  history: BisectRoundView[];
  suspects: BisectUnitView[];
  conflict_a: BisectUnitView[];
  conflict_b: BisectUnitView[];
  save_backups: BisectSaveBackup[];
  saves_changed: string[];
  last_exit: GameExitVerdict | null;
  state_mismatch: boolean;
  skipped_paths: string[];
}

export interface BisectSuspect {
  unit: BisectUnitView;
  installed_version: string;
  has_update: boolean;
  latest_version: string | null;
  base_url: string | null;
  compat_status: string;
  compat_explain_zh: string;
  unofficial_url: string | null;
  unofficial_version: string | null;
  log_lines: string[];
}

export interface BisectReport {
  status: BisectState["status"];
  rounds_used: number;
  suspects: BisectSuspect[];
  conflict_a: BisectUnitView[];
  conflict_b: BisectUnitView[];
  log_excerpt: string[];
  issues: SmapiLogIssue[];
}

export interface BisectFinishResult {
  restored_count: number;
  kept_disabled: BisectUnitView[];
  skipped_paths: string[];
  job_id: string | null;
}

// ── Q. NPC 外观选择（内置 SMAPI 模组联动） ────────────────────────────────

export type NpcLookKind = "portrait" | "sprite" | "both" | "hd";
export type NpcLookResetKind = NpcLookKind | "all";
export type HdPortraitSourceKind =
  | "vanilla"
  | "direct_folder"
  | "content_pack"
  | "hdp_aggregate"
  | "hdp_sideload";

export interface NpcLookCleanedChoice {
  npc_id: string;
  display_name: string;
  kind: "portrait" | "sprite" | "hd" | string;
  removed_option_id: string;
  reason: string;
}

export interface NpcLookStatus {
  installed: boolean;
  enabled: boolean;
  installed_version: string | null;
  bundled_version: string;
  update_available: boolean;
  rel_path: string | null;
  looks_generated_at: string | null;
  looks_exists: boolean;
  switchable_npc_count: number;
  customized_npc_count: number;
  cleaned_choices: NpcLookCleanedChoice[];
}

export type NpcLookModAction =
  | "installed"
  | "enabled"
  | "updated"
  | "updated_and_enabled"
  | "repaired"
  | "repaired_and_enabled"
  | "already_ready"
  | "disabled"
  | "already_disabled"
  | "not_installed";

export interface NpcLookModActionResult {
  job_id: string | null;
  action: NpcLookModAction | string;
  message: string;
  status: NpcLookStatus;
  cleaned_choices: NpcLookCleanedChoice[];
}

export interface NpcLookSetSummary {
  /** 稳定 id：套件 suite_key，原版为 "vanilla" */
  id: string;
  name: string;
  has_portrait: boolean;
  has_sprite: boolean;
}

export interface NpcLookNpcSummary {
  npc_id: string;
  display_name: string;
  portraiture_managed: boolean;
  portrait_option_count: number;
  sprite_option_count: number;
  /** V1.5：实际可用的 Portraiture 高清文件夹数（不含固定项 "vanilla"） */
  hd_option_count: number;
  portrait_default_option_id: string | null;
  sprite_default_option_id: string | null;
  /** null 表示默认 */
  selected_portrait_id: string | null;
  /** null 表示默认 */
  selected_sprite_id: string | null;
  /** V1.5：null 表示跟随 Portraiture，"vanilla" 表示不用高清，其余为指定文件夹名 */
  selected_hd_id: string | null;
  has_custom_choice: boolean;
  has_partial_option: boolean;
  sets: NpcLookSetSummary[];
}

export interface NpcLookHdFolderSummary {
  /** 与 choices.json hd 取值一致（文件夹名） */
  id: string;
  /** 传给 Portraiture setPreset 的文件夹名 */
  folder: string;
  /** 面向玩家展示的名称 */
  name: string;
  source_kind: HdPortraitSourceKind | string;
  source_unique_id: string | null;
  suite_key: string | null;
  /** 该文件夹覆盖的角色数量 */
  npc_count: number;
}

export interface NpcLookSummaryResponse {
  status: NpcLookStatus;
  switchable_npc_count: number;
  portrait_switchable_count: number;
  sprite_switchable_count: number;
  /** V1.5：拥有至少 1 个实际 Portraiture 高清文件夹的角色数 */
  hd_switchable_count: number;
  customized_npc_count: number;
  /** V1.5：本机是否已安装 Portraiture 本体 */
  portraiture_installed: boolean;
  /** V1.5：Portraiture 本体是否已启用 */
  portraiture_enabled: boolean;
  /** V1.5：PortraiturePlus 是否已启用 */
  portraiture_plus_enabled: boolean;
  /** V1.5：Portraiture 当前全局 active 文件夹名 */
  portraiture_active_folder: string | null;
  /** V1.5：全库可用的高清文件夹汇总列表 */
  hd_folders: NpcLookHdFolderSummary[];
  items: NpcLookNpcSummary[];
}

export interface NpcLookOptionView {
  id: string;
  name: string;
  is_default: boolean;
  is_selected: boolean;
  partial: boolean;
  notes: string[];
  variant_count: number;
  variant_labels: string[];
  preview: NpcAvatarRef | null;
}

export interface NpcLookSlotCandidates {
  default_option_id: string | null;
  selected_option_id: string | null;
  options: NpcLookOptionView[];
}

export interface NpcLookHdOptionView {
  /** 写入 choices.json hd 字段的值："vanilla" 或 Portraiture 文件夹名 */
  id: string;
  /** 传给 Portraiture setPreset 的运行时文件夹名（不用高清固定为 "Vanilla"） */
  folder: string;
  /** 面向玩家展示的名称 */
  name: string;
  source_kind: HdPortraitSourceKind | string;
  /** 内容包或侧载包的组件 UniqueID（直放文件夹与固定项为 null） */
  source_unique_id: string | null;
  /** 关联的模组套件 key（供预览链路与同套件识别使用） */
  suite_key: string | null;
  /** 当前是否处于显式选中态 */
  is_selected: boolean;
  /** 是否包含需要启用 PortraiturePlus 才按条件生效的变体文件 */
  requires_portraiture_plus: boolean;
  /** 面向玩家的中文补充说明 */
  notes: string[];
  /** 变体数量 */
  variant_count: number;
  /** 季节/地点/节日等变体中文标签列表 */
  variant_labels: string[];
  /** 单格边长像素（max(width / 2, 64)，如 512 宽高清立绘为 256） */
  tile_size: number | null;
  /** 缩略图引用（复用 NpcAvatarRef 与 read_preview_images 预览链路） */
  preview: NpcAvatarRef | null;
}

export interface NpcLookHdWarning {
  rel_path: string;
  reason: string;
}

export interface NpcLookHdSlotCandidates {
  /** null 表示跟随 Portraiture，"vanilla" 表示不用高清，其余为指定文件夹名 */
  selected_option_id: string | null;
  /** 高清候选项列表（有可用文件夹时第 1 项固定为 "vanilla"） */
  options: NpcLookHdOptionView[];
  /** 不可读或异常文件警告列表 */
  warnings: NpcLookHdWarning[];
}

export interface NpcLookCandidatesResponse {
  npc_id: string;
  display_name: string;
  portraiture_managed: boolean;
  mod_installed: boolean;
  mod_enabled: boolean;
  /** V1.5：本机是否已安装 Portraiture 本体 */
  portraiture_installed: boolean;
  /** V1.5：Portraiture 本体当前是否已启用 */
  portraiture_enabled: boolean;
  /** V1.5：PortraiturePlus 当前是否已启用 */
  portraiture_plus_enabled: boolean;
  /** V1.5：Portraiture 当前全局 active 文件夹名 */
  portraiture_active_folder: string | null;
  portrait: NpcLookSlotCandidates;
  sprite: NpcLookSlotCandidates;
  /** V1.5：Portraiture 高清立绘候选槽位 */
  hd: NpcLookHdSlotCandidates;
  sets: NpcLookSetSummary[];
}

export interface SetNpcLookChoiceRequest {
  npc_id: string;
  kind: NpcLookKind;
  /** null 表示恢复默认（hd 槽位为跟随 Portraiture）；kind === "hd" 时可传 "vanilla" 或文件夹名；kind === "both" 时对不存在该套的类型写默认 */
  option_id: string | null;
}

export interface SetNpcLookChoiceResult {
  npc_id: string;
  display_name: string;
  kind: NpcLookKind | string;
  selected_portrait_id: string | null;
  selected_sprite_id: string | null;
  /** V1.5：当前高清立绘选择（null = 跟随 Portraiture，"vanilla" = 不用高清，其余为指定文件夹名） */
  selected_hd_id: string | null;
  applied_portrait: boolean;
  applied_sprite: boolean;
  /** V1.5：本次调用是否修改或应用了 hd 槽位 */
  applied_hd: boolean;
  portraiture_managed: boolean;
  /** V1.5 / V1.6：分开选模式修改了普通立绘（未联动修改 hd）但当前角色存在优先显示的 Portraiture 高清立绘（且未选 "vanilla"）时为 true */
  hd_occluding_portrait: boolean;
  /** V1.6：整套换（kind === "both"）切到有普通立绘且同套件无唯一对应高清的套时，后端自动把原本非 "vanilla" 的高清选择改成 "vanilla" 时为 true */
  hd_auto_disabled: boolean;
  /** V1.6：本次调用修改前该角色的 hd 选择（null = 跟随 Portraiture，"vanilla" = 不用高清，其余为文件夹名），用于「改回高清」精准还原 */
  previous_hd_id: string | null;
  message: string;
}

export interface ResetNpcLookChoicesRequest {
  npc_ids?: string[] | null;
  /** 默认 both（重置立绘+行走图）；传 hd 仅重置高清立绘；传 all 重置全部 */
  kind?: NpcLookResetKind | null;
}

export interface ApplyNpcLookSetToAllRequest {
  /** 套 id（kind 为 both/portrait/sprite 时取 NpcLookSetSummary.id；kind 为 hd 时取 "vanilla" 或高清文件夹名） */
  set_id: string;
  /** 默认 both */
  kind?: NpcLookKind | null;
}

export interface ApplyNpcLookSetToAllResult {
  set_id: string;
  set_name: string;
  kind: NpcLookKind | string;
  /** 有这一套、被设成它的（含原本就是它的） */
  applied_count: number;
  /** 其中选择真的变了的 */
  changed_count: number;
  /** 没有这一套、保持不变的 */
  skipped_count: number;
  /** V1.6：整套换（kind === "both"）时高清立绘被自动从非 "vanilla" 改成 "vanilla" 的角色数 */
  hd_auto_disabled_count: number;
  applied_npc_ids: string[];
  message: string;
}

export interface ResetNpcLookChoicesResult {
  reset_count: number;
  reset_npc_ids: string[];
  message: string;
}

// ── O. V1.5 存档安全 A/B · 从存档启动 · 汉化总览 · 嵌套父子停用 ───────────

export type SaveContentCategory =
  | "items"
  | "locations"
  | "npcs"
  | "buildings"
  | "crops"
  | "farms"
  | "other";

export interface SaveContentEntry {
  category: SaveContentCategory | string;
  /** 类别中文短名（如「物品」「地点」「角色」「建筑」「作物或果树」「农场类型」「其他」） */
  label_zh: string;
  /** 新增条目数量（无法精确计数的内容包可为 0，仅展示 summary_zh） */
  count: number;
  /** 给玩家看的大白话短句（如「新增 23 种物品」「新增地点 2 处」「新增角色：艾莉莎」） */
  summary_zh: string;
  /** 代表性条目或角色中文名样例（最多 5 项） */
  examples: string[];
}

export interface SaveContentRiskItem {
  suite_key: string;
  display_name: string;
  category: string;
  /** direct 直接要停用/卸载的模组 | cascade 因前置被停用而连带失效的已启用下游模组 */
  reason_kind: "direct" | "cascade" | string;
  /** reason_kind === "cascade" 时导致连带失效的前置模组名称 */
  via_suite_name?: string | null;
  save_content: SaveContentEntry[];
}

export type VersionAffectedReasonKind =
  | "unmet_api"
  | "unmet_game"
  | "compat_broken"
  | "compat_unofficial";

export interface VersionAffectedMod {
  suite_key: string;
  display_name: string;
  installed_version: string;
  enabled_state: EnabledState | string;
  reason_kind: VersionAffectedReasonKind | string;
  required_version: string | null;
  reason_zh: string;
  has_update: boolean;
}

export interface VersionChangeCheck {
  game_changed: boolean;
  smapi_changed: boolean;
  old_game_version: string | null;
  new_game_version: string | null;
  old_smapi_version: string | null;
  new_smapi_version: string | null;
  /** 游戏更新了但 SMAPI 文件未更新时为 true */
  smapi_lagging_behind_game: boolean;
  /** 顶部一句话变化摘要 */
  summary_zh: string;
  /** 给玩家看的大白话建议列表 */
  advice_zh: string[];
  unmet_api_mods: VersionAffectedMod[];
  unmet_game_mods: VersionAffectedMod[];
  compat_problem_mods: VersionAffectedMod[];
}

export interface SaveProfileMismatchNotice {
  save_folder: string;
  farm_name: string;
  farmer_name: string;
  /** 上次游玩时处于激活态的方案 ID（当时未选方案时为 null） */
  played_profile_id: string | null;
  played_profile_name: string;
  bound_profile_ids: string[];
  bound_profile_names: string[];
  detected_via: "smapi_log" | "save_mtime" | string;
  recorded_at: string;
  /** 给玩家看的大白话完整提醒（如「上次你用「方案 A」玩了绑定「方案 B」的存档「太阳」」） */
  message_zh: string;
}

export type LaunchForSaveStatus =
  | "launched"
  | "launched_unbound"
  | "choose_profile"
  | "needs_save_risk_confirm"
  | "needs_version_confirm"
  | "dry_run";

export type SaveBindingState = "single" | "multiple" | "unbound";

export interface LaunchForSaveRequest {
  save_folder: string;
  /** 绑定了多个方案时，玩家选定后传入所选方案 ID */
  chosen_profile_id?: string | null;
  /** 为 true 时仅预检，不切换、不备份、不启动 */
  dry_run?: boolean;
  /** 玩家已确认 F1 停用存档内容风险时传 true */
  confirm_save_risk?: boolean;
  /** F1 风险确认时额外指定备份的旧方案存档文件夹 */
  extra_backup_save_folder?: string | null;
  /** 透传给 F2：确认已知悉游戏或 SMAPI 版本变化 */
  acknowledge_version_change?: boolean;
  /** 透传给 F2：启动前备份全部存档 */
  backup_all_saves?: boolean;
  /** 未绑定任何方案直接启动时是否备份该存档（省略时跟随设置） */
  backup_save?: boolean | null;
  extra_args?: string | null;
}

export interface LaunchForSaveResponse {
  status: LaunchForSaveStatus | string;
  binding_state: SaveBindingState | string;
  save_folder: string;
  farm_name: string;
  candidate_profiles: ModProfile[];
  applied_profile: ModProfile | null;
  active_profile: ModProfile | null;
  switch_report: ProfileSwitchReport | null;
  extra_backup_created: SaveBackupRecord | null;
  version_change: VersionChangeCheck | null;
  launch_result: LaunchGameResult | null;
  message: string;
}

export interface ResolveSaveProfileMismatchRequest {
  /** dismiss 仅关闭提醒 | rebind_to_played 把该存档改成绑定上次实际游玩的方案并关闭提醒 */
  action: "dismiss" | "rebind_to_played";
}

export type LocalizationOverviewKind =
  | "builtin_i18n"
  | "native_cn"
  | "overlay_paired"
  | "overlay_unpaired"
  | "standalone_translation_mod"
  | "direct_content_cn"
  | "no_text"
  | "untranslated_with_text";

export interface LocalizationOverviewSuiteItem {
  suite_key: string;
  display_name: string;
  category: string;
  enabled_state: EnabledState | string;
  installed_version: string;
  nexus_mod_id: string | null;
  pairing_count: number;
  pairing_names: string[];
  missing_zh_keys: number;
  /** 是否含 i18n/default.json（为 true 的第 8 类模组可直接跳去「补翻缺的中文」） */
  has_i18n_default: boolean;
  note_zh: string;
}

export interface LocalizationOverviewGroup {
  kind: LocalizationOverviewKind | string;
  /** 固定序号 1..8 */
  order: number;
  title_zh: string;
  description_zh: string;
  count: number;
  items: LocalizationOverviewSuiteItem[];
}

export interface LocalizationOverviewResponse {
  total_suites: number;
  excluded_builtin_count: number;
  total_pairings: number;
  hint_zh: string;
  groups: LocalizationOverviewGroup[];
}

// ── S. V1.6 管家自更新（App Self-Update） ─────────────────────────────────

export type AppUpdateProgressPhase =
  | "checking"
  | "available"
  | "downloading"
  | "verifying"
  | "verified"
  | "applying"
  | "applied"
  | "cancelled"
  | "failed";

export type AppUpdateRestartReason = "upgrade" | "rollback";

export interface AppUpdateReleaseInfo {
  version: string;
  tag_name: string;
  name: string;
  published_at: string | null;
  body: string;
  html_url: string;
  asset_name: string;
  asset_size: number;
  download_url: string;
  digest: string;
  sha256: string;
}

export interface AppUpdateStatus {
  current_version: string;
  has_update: boolean;
  is_skipped: boolean;
  should_prompt: boolean;
  skipped_version: string | null;
  last_checked_at: string | null;
  from_cache: boolean;
  latest: AppUpdateReleaseInfo | null;
  downloading: boolean;
  downloaded_version: string | null;
  downloaded_path: string | null;
  pending_restart: boolean;
  pending_restart_version: string | null;
  restart_reason: AppUpdateRestartReason | string | null;
  can_rollback: boolean;
  rollback_version: string | null;
  rollback_backed_up_at: string | null;
  exe_path: string;
  exe_dir_writable: boolean;
  game_running: boolean;
  /** 当前是否正处于闪退排查进行中（进行中禁止回退管家版本） */
  bisect_active: boolean;
  /** 是否必须立即重启管家（回退数据库后旧版表结构已变更，不可允许「稍后手动重启」） */
  must_restart_immediately: boolean;
  releases_page_url: string;
}

export interface CheckAppUpdateRequest {
  /** false（默认）：受 SettingsPublic.auto_check_app_update 控制，关闭或 6 小时内已检查过时直接返回本地状态；true：手动点击立即请求 GitHub */
  force?: boolean;
}

export interface DownloadAppUpdateRequest {
  /** 可选校验期望下载的目标版本号；省略时下载当前检测到的最新版本 */
  version?: string | null;
}

export interface AppUpdateDownloadResult {
  version: string;
  temp_path: string;
  size_bytes: number;
  sha256: string;
  reused_existing: boolean;
  message: string;
  status: AppUpdateStatus;
}

export interface AppUpdateApplyResult {
  previous_version: string;
  target_version: string;
  exe_path: string;
  old_exe_path: string;
  backup_dir: string;
  message: string;
  status: AppUpdateStatus;
}

export interface AppUpdateRenameStep {
  from_filename: string;
  to_filename: string;
}

/** APP_UPDATE_SWAP_BROKEN 的 details。旧版可能只给出最后一步。 */
export interface AppUpdateSwapBrokenDetails extends AppUpdateRenameStep {
  rename_steps?: AppUpdateRenameStep[];
  from_path: string;
  to_path: string;
  exe_dir: string;
  swap_error: string;
  heal_error: string;
  releases_url: string;
  /** 数据恢复也失败时的保护副本目录，IO_ERROR 也可能单独提供此字段。 */
  guard_dir?: string;
}

export interface AppUpdateRollbackResult {
  restored_version: string | null;
  exe_path: string;
  restored_db: boolean;
  restored_settings: boolean;
  /** 是否必须立即重启管家（回退成功后恒为 true，前端不可提供「稍后手动重启」） */
  must_restart_immediately: boolean;
  message: string;
  status: AppUpdateStatus;
}

export interface SkipAppUpdateRequest {
  /** 传入版本号（如 "1.6.0"）跳过该版提醒；传 null 或空串恢复提醒 */
  version?: string | null;
}

// ── R. V1.6 进存档时的保护：存档模组识别、期望文件同步与游戏内读档拦截 ───────────

export type SaveModDetectionSource = "save_scan" | "manager_history" | "both";

export type SaveGuardSaveStatusKind =
  | "ok"
  | "missing_mods"
  | "profile_mismatch"
  | "both"
  | "unscanned";

export interface InspectSaveModsRequest {
  save_folder: string;
  /** 为 true 时忽略缓存强制重新扫描该存档 XML 与附属文件 */
  force_rescan?: boolean;
}

export interface SyncSaveGuardRequest {
  /** 为 true 时强制重新扫描全部存档，否则仅增量扫描主存档 mtime 变新的存档 */
  force_rescan?: boolean;
}

export interface SaveUsedModItem {
  suite_key: string;
  display_name: string;
  category: string;
  /** 读档时必须在 Helper.ModRegistry.IsLoaded 中全部加载的组件 UniqueID 列表 */
  required_unique_ids: string[];
  /** 本地 Mods/ 中是否仍装有该模组 */
  installed: boolean;
  /** required_unique_ids 对应组件在当前 Mods/ 下是否全部处于实际启用可加载态 */
  currently_enabled: boolean;
  /** 是否因外层父模组或目录停用而连带停用 */
  parent_disabled: boolean;
  /** 识别来源：save_scan | manager_history | both */
  source: SaveModDetectionSource | string;
  /** 该模组会往存档里新增的内容分类摘要 */
  save_content: SaveContentEntry[];
  /** 本存档内实际扫描命中的证据短句 */
  save_evidence_zh: string | null;
  /** 缺少该模组进档并睡觉存档的大白话后果说明 */
  consequence_zh: string;
}

export interface SaveModsDetailResponse {
  save_folder: string;
  farm_name: string;
  farmer_name: string;
  save_size_bytes: number;
  bound_profile_ids: string[];
  bound_profile_names: string[];
  active_profile_id: string | null;
  active_profile_name: string | null;
  /** 该存档已绑定方案且当前激活方案不在绑定列表中时为 true */
  profile_mismatch: boolean;
  from_cache: boolean;
  scan_duration_ms: number;
  scanned_at: string;
  missing_mod_count: number;
  uninstalled_mod_count: number;
  used_mods: SaveUsedModItem[];
}

export interface SaveGuardSaveSummary {
  save_folder: string;
  farm_name: string;
  farmer_name: string;
  bound_profile_ids: string[];
  bound_profile_names: string[];
  profile_mismatch: boolean;
  used_mod_count: number;
  missing_mod_count: number;
  uninstalled_mod_count: number;
  /** 最多前 5 个当前缺失模组的显示名 */
  missing_mod_names: string[];
  status_kind: SaveGuardSaveStatusKind | string;
  status_zh: string;
  last_scanned_at: string | null;
}

/** 进存档保护的首个阻塞原因。manifest 系列指 save-guard.json。 */
export type SaveGuardReason =
  | "ready" | "not_installed" | "disabled" | "version_too_low"
  | "bisect_paused" | "dll_missing" | "switch_off" | "switch_unknown"
  | "manifest_missing" | "manifest_corrupt" | "manifest_unsupported" | "manifest_bisect_stale";

export interface SaveGuardStatusResponse {
  builtin_installed: boolean;
  builtin_enabled: boolean;
  builtin_version: string | null;
  bundled_version: string;
  /** 已装内置模组版本 >= 1.2.0 且处于启用态时为 true */
  builtin_supports_save_guard: boolean;
  update_available: boolean;
  builtin_rel_path: string | null;
  expectation_file_exists: boolean;
  expectation_generated_at: string | null;
  expectation_file_path: string | null;
  active_profile_id: string | null;
  active_profile_name: string | null;
  bisect_active: boolean;
  /** 仅 guard_reason 为 ready 时为 true */
  guard_ready: boolean;
  guard_reason: SaveGuardReason;
  /** 内置组件所在套件的实际键，可传入 get_mod_configs。未安装或未匹配时为 null。 */
  builtin_suite_key: string | null;
  hint_zh: string;
  saves: SaveGuardSaveSummary[];
}

export interface SyncSaveGuardResult {
  synced: boolean;
  wrote_file: boolean;
  /** 游戏运行中跳过落盘、已登记待写标记并在游戏退出后统一同步时为 true */
  deferred: boolean;
  expectation_file_path: string | null;
  generated_at: string;
  total_saves: number;
  rescanned_saves: number;
  cached_saves: number;
  scan_duration_ms: number;
  message: string;
}

// ── Q. V1.6 启动加速与耗时体检（Boot Performance & Load Optimizations） ────────

export type BootStageKey =
  | "smapi_init"
  | "mod_metadata_scan"
  | "dll_load_and_entry"
  | "game_load_content"
  | "game_launched_event"
  | "cp_first_tick_parse"
  | "first_tick_asset_propagation"
  | "locale_switch_propagation";

export interface BootStageTiming {
  stage_key: BootStageKey | string;
  /** 固定展示序号 1..8 */
  order: number;
  title_zh: string;
  duration_ms: number;
  share_pct: number;
  start_offset_ms: number;
  end_offset_ms: number;
  start_line: number | null;
  end_line: number | null;
  explain_zh: string;
  /** 阶段内部游戏自报 Stopwatch 毫秒数（仅供核对，不与并发阶段重复累加） */
  internal_elapsed_ms: number | null;
}

export type BootEvidenceKind =
  | "self_reported"
  | "smapi_asset_edit"
  | "exclusive_log_block";

export interface BootModTimingAttribution {
  mod_name: string;
  matched_suite_key: string | null;
  display_name: string | null;
  category: string | null;
  duration_ms: number;
  hit_count: number;
  stage_key: BootStageKey | string;
  evidence_kind: BootEvidenceKind | string;
  confidence: "exact" | "high" | string;
  target_assets: string[];
  line_numbers: number[];
  summary_zh: string;
}

export type BootAdvisorySeverity = "recommend" | "info" | "warning";

export type BootAdvisoryActionKind =
  | "apply_boot_optimization"
  | "open_exclusive_group"
  | "open_mod_config"
  | "toggle_mods"
  | "system_graphics_guide"
  | "none";

export interface BootAdvisorySuggestedAction {
  /** 建议调用的既有命令类型（不新增专用命令） */
  kind: "toggle_mods" | string;
  target_type: "suite" | string;
  suite_key: string;
  display_name: string;
  enable: boolean;
  currently_enabled: boolean;
  consequence_zh: string;
}

export interface BootHealthAdvisory {
  advisory_id: string;
  severity: BootAdvisorySeverity | string;
  title_zh: string;
  detail_zh: string;
  estimated_saving_zh: string | null;
  action_kind: BootAdvisoryActionKind | string;
  action_target: string | null;
  related_suite_keys: string[];
  suggested_action?: BootAdvisorySuggestedAction | null;
}

export interface BootTimingBreakdown {
  timing_source: "live_watch" | "log_seconds" | string;
  precision_ms: number;
  reached_title_ready: boolean;
  title_ready_anchor:
    | "locale_set"
    | "first_tick_propagated"
    | "window_client_size"
    | "console_help_fallback"
    | string
    | null;
  title_ready_line: number | null;
  process_spawn_ms: number | null;
  mods_ready_ms: number | null;
  total_to_title_ms: number | null;
  gpu_name: string | null;
  is_integrated_gpu: boolean;
  stages: BootStageTiming[];
  slow_mods: BootModTimingAttribution[];
  advisories: BootHealthAdvisory[];
}

export type BootModChangeKind =
  | "installed"
  | "uninstalled"
  | "updated"
  | "enabled"
  | "disabled";

export interface BootModChangeItem {
  change_kind: BootModChangeKind | string;
  suite_key: string;
  display_name: string;
  category: string;
  old_version: string | null;
  new_version: string | null;
}

export interface BootRunDiff {
  previous_run_id: string;
  previous_launched_at: string;
  previous_profile_name: string | null;
  previous_total_ms: number | null;
  /** 本次总耗时减去对比基准总耗时（正数为变慢，负数为变快） */
  delta_ms: number | null;
  fingerprint_changed: boolean;
  installed: BootModChangeItem[];
  uninstalled: BootModChangeItem[];
  updated: BootModChangeItem[];
  enabled: BootModChangeItem[];
  disabled: BootModChangeItem[];
  optimization_changes: string[];
  summary_zh: string;
}

export type BootRunStatus =
  | "completed"
  | "exited_before_title"
  | "crashed"
  | "timeout"
  | "aborted";

export interface BootRunSummary {
  run_id: string;
  launched_at: string;
  ready_at: string | null;
  status: BootRunStatus | string;
  profile_id: string | null;
  profile_name: string | null;
  target_save_folder: string | null;
  game_version: string | null;
  smapi_version: string | null;
  enabled_suite_count: number;
  enabled_component_count: number;
  loaded_mod_count: number;
  content_pack_count: number;
  mods_fingerprint: string;
  timing_source: "live_watch" | "log_seconds" | string;
  mods_ready_ms: number | null;
  total_to_title_ms: number | null;
  delta_vs_prev_ms: number | null;
  diff_summary_zh: string | null;
  top_stages: BootStageTiming[];
  top_slow_mods: BootModTimingAttribution[];
  applied_optimizations: string[];
  has_log_snapshot: boolean;
}

export interface ListBootRunsRequest {
  limit?: number | null;
  profile_id?: string | null;
}

export interface BootRunListResponse {
  runs: BootRunSummary[];
  total_recorded: number;
  retention_limit: number;
  log_snapshot_retention_limit: number;
  latest_completed: BootRunSummary | null;
  latest_diff: BootRunDiff | null;
  fastest_total_ms: number | null;
  median_total_ms: number | null;
}

export interface BootRunDetailRequest {
  run_id?: string | null;
  log_path?: string | null;
  compare_with_run_id?: string | null;
}

export interface BootRunDetailResponse {
  run: BootRunSummary | null;
  log_path: string | null;
  breakdown: BootTimingBreakdown;
  diff: BootRunDiff | null;
}

export interface MusicStreamModPreview {
  suite_key: string | null;
  unique_id: string;
  display_name: string;
  category: string;
  eligible_music_track_count: number;
  eligible_ogg_bytes: number;
  already_streamed_count: number;
  untouched_sound_count: number;
  untouched_ambient_count: number;
  sample_cue_ids: string[];
}

export type BootOptimizationStatus =
  | "not_applied"
  | "applied"
  | "outdated"
  | "disabled"
  | "not_needed";

export interface BootOptimizationItemPreview {
  optimization_id: string;
  title_zh: string;
  builtin_unique_id: string;
  target_rel_path: string;
  status: BootOptimizationStatus | string;
  zero_gameplay_impact: boolean;
  what_it_does_zh: string;
  safety_boundaries_zh: string[];
  eligible_mod_count: number;
  eligible_track_count: number;
  eligible_ogg_bytes: number;
  already_streamed_track_count: number;
  untouched_sound_or_wav_count: number;
  external_accelerator_detected: string | null;
  expected_benefit_zh: string;
  notes_zh: string[];
  affected_mods: MusicStreamModPreview[];
}

export interface BootOptimizationPreviewResponse {
  items: BootOptimizationItemPreview[];
  advisories: BootHealthAdvisory[];
}

export interface ApplyBootOptimizationRequest {
  optimization_id: string;
  dry_run?: boolean;
}

export interface RevertBootOptimizationRequest {
  optimization_id: string;
  mode?: "trash" | "disable" | null;
  dry_run?: boolean;
}

export interface BootOptimizationActionResult {
  optimization_id: string;
  action:
    | "applied"
    | "updated"
    | "enabled"
    | "disabled"
    | "trashed"
    | "noop"
    | "dry_run"
    | string;
  dry_run: boolean;
  job_id: string | null;
  trash_id: string | null;
  patched_mod_count: number;
  patched_track_count: number;
  patched_ogg_bytes: number;
  message: string;
  item: BootOptimizationItemPreview;
}

/** `smapi_launch_update` 实时事件 `data` 载荷结构（V1.6 向后兼容扩展） */
export interface SmapiLaunchUpdateData {
  mods: number;
  packs: number;
  errors: number;
  warnings: number;
  load_ms: number | null;
  phase: "loading" | "ready" | "timeout" | "exited";
  /** V1.6 Q 节新增：当前所处的细分启动阶段键 */
  sub_phase?: BootStageKey | "title_ready" | string | null;
  /** V1.6 Q 节新增：面向玩家的实时加载阶段大白话说明 */
  sub_phase_zh?: string | null;
  /** V1.6 Q 节新增：自点击启动起算的实时已耗时毫秒数 */
  elapsed_ms?: number | null;
  /** V1.6 Q 节新增：到达 `Mods loaded and ready!` 的毫秒数 */
  mods_ready_ms?: number | null;
  /** V1.6 Q 节新增：真正到达标题画面就绪锚点的总毫秒数 */
  title_ready_ms?: number | null;
  /** V1.6 Q 节新增：本次启动写入 `boot_runs` 后的记录 ID */
  boot_run_id?: string | null;
}
