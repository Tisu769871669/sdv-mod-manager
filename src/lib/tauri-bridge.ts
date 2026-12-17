// SDV Mod Manager — Tauri v2 IPC Bridge
// 生产运行于 Tauri WebView2 时直接调用原生 Rust invoke / listen；
// 在纯浏览器预览/无头视觉验收模式下回退到有状态内存 Mock 后端（src/lib/mock-backend.ts）。

import type {
  AppErrorPayload,
  BisectAnswerRequest,
  BisectFinishRequest,
  BisectFinishResult,
  BisectPreview,
  BisectPreviewRequest,
  BisectReport,
  BisectStartRequest,
  BisectState,
  GameExitVerdict,
  RollbackJobsRequest,
  RollbackJobsResult,
  AvatarResult,
  CreatePlaythroughRequest,
  ExclusiveCandidate,
  ExclusiveComparisonResponse,
  ExclusiveGroup,
  GlobalHotkeysResponse,
  InstallNexusBundleRequest,
  InstallNexusBundleResponse,
  NexusModBundleResponse,
  NexusModIdPayload,
  NexusSearchRequest,
  NexusSearchResponse,
  PreviewAssetsRequest,
  ReadPreviewImagesRequest,
  SaveSuiteNoteRequest,
  SuiteGuideRequest,
  SuiteGuideResponse,
  SuitePreviewResponse,
  SyncSummariesRequest,
  SyncSummariesResult,
  TranslateSummariesRequest,
  TranslateSummariesResult,
  SaveSuiteSummaryZhRequest,
  FetchChangelogRequest,
  SuiteChangelogResponse,
  TranslateChangelogRequest,
  ExclusiveGroupIdPayload,
  ExclusiveSelectResult,
  ModConfigFile,
  PlaythroughCreateResult,
  SaveExclusiveGroupRequest,
  SaveModConfigRequest,
  SelectExclusiveOptionRequest,
  SetSuiteAvatarRequest,
  SuggestExclusiveRequest,
  SuiteConfigsResponse,
  SuiteKeysPayload,
  SyncThumbnailsRequest,
  SyncThumbnailsResult,
  UniqueIdPayload,
  AppEvent,
  ApplyStagingRequest,
  AutoGithubDownloadRequest,
  BackupSaveRequest,
  BatchDiscoverRequest,
  BatchDiscoverResponse,
  CategoryNode,
  CreateCategoryRequest,
  CreateProfileRequest,
  DeferSuiteRequest,
  DependencyGraphResponse,
  DetectedPaths,
  DisableImpactRequest,
  DisableImpactResponse,
  DiscoverPairingsResponse,
  DownloadBatchResult,
  HealthStatus,
  I18nDiffResponse,
  ImportPairingsRequest,
  ImportPairingsResponse,
  InstallJobReport,
  JobIdPayload,
  JobRecord,
  JobReport,
  LaunchGameRequest,
  LaunchGameResult,
  ModProfile,
  ModSuite,
  ModSuiteDetail,
  MoveCategoryRequest,
  NexusPremiumDownloadRequest,
  NxmIngestRequest,
  NxmStatus,
  OptionalSaveFolderPayload,
  OverviewResponse,
  PairingIdPayload,
  PathPayload,
  ProfileIdPayload,
  ProfileSwitchReport,
  SaveBackupIdPayload,
  SaveBackupRecord,
  SaveGameInfo,
  SavePairingRequest,
  ScanFolderRequest,
  ScanRequest,
  ScanResponse,
  SetTagsRequest,
  SettingsPublic,
  SimpleOk,
  SmapiLogFileSummary,
  SmapiLogReport,
  SmapiLogRequest,
  StageIdPayload,
  StagePathsRequest,
  StagingItem,
  StagingListResponse,
  SuiteKeyPayload,
  SuiteListResponse,
  SuiteQuery,
  SwitchProfileRequest,
  TagCount,
  ToggleModsRequest,
  ToggleModsResult,
  TranslateI18nRequest,
  TranslateI18nResponse,
  TranslationPairing,
  TrashEntry,
  TrashIdPayload,
  UninstallRequest,
  UpdateI18nEntryRequest,
  UpdateProfileRequest,
  UpdateQueueResponse,
  UpdateSettingsRequest,
  UpdateStagingRequest,
  VaultSnapshotRequest,
  VaultSnapshotSummary,
  TranslateCompatRequest,
  TranslateCompatResult,
  MissingDepsResponse,
  InstallMissingDepsRequest,
  InstallMissingDepsResponse,
  UploadSmapiLogRequest,
  UploadSmapiLogResponse,
  ApplyUpdatesBatchRequest,
  ApplyUpdatesBatchResponse,
  MarkStagingPairingsRequest,
  MarkStagingPairingsResult,
  AdoptI18nWordingRequest,
  AdoptI18nWordingResult,
  QueueDownloadTrackRequest,
  NpcDetailRequest,
  NpcDetailResponse,
  NpcListResponse,
  NpcLookStatus,
  NpcLookModActionResult,
  NpcLookSummaryResponse,
  NpcLookCandidatesResponse,
  SetNpcLookChoiceRequest,
  SetNpcLookChoiceResult,
  ResetNpcLookChoicesRequest,
  ResetNpcLookChoicesResult,
  ApplyNpcLookSetToAllRequest,
  ApplyNpcLookSetToAllResult,
  LaunchForSaveRequest,
  LaunchForSaveResponse,
  ResolveSaveProfileMismatchRequest,
  LocalizationOverviewResponse,
  AppUpdateStatus,
  CheckAppUpdateRequest,
  DownloadAppUpdateRequest,
  AppUpdateDownloadResult,
  AppUpdateApplyResult,
  AppUpdateRollbackResult,
  SkipAppUpdateRequest,
  InspectSaveModsRequest,
  SyncSaveGuardRequest,
  SaveModsDetailResponse,
  SaveGuardStatusResponse,
  SyncSaveGuardResult,
  ListBootRunsRequest,
  BootRunListResponse,
  BootRunDetailRequest,
  BootRunDetailResponse,
  BootOptimizationPreviewResponse,
  ApplyBootOptimizationRequest,
  RevertBootOptimizationRequest,
  BootOptimizationActionResult,
} from "./ipc-types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export class IpcError extends Error {
  code: string;
  details?: unknown;
  constructor(payload: AppErrorPayload) {
    super(payload.message || payload.error);
    this.name = "IpcError";
    this.code = payload.error || "INTERNAL_ERROR";
    this.details = payload.details;
  }
}

/**
 * 浏览器预览模式下的有状态 Mock 后端（懒加载，独立 chunk）。
 * Tauri 运行时绝不会加载该模块：所有调用 100% 走原生 `@tauri-apps/api/core` invoke。
 */
let mockModule: Promise<typeof import("./mock-backend")> | null = null;
function loadMock(): Promise<typeof import("./mock-backend")> {
  // 仅开发环境（vite dev）才会引用 mock 后端；生产构建中 import.meta.env.DEV 为常量 false，
  // 下方动态 import 分支被整体剔除，dist/ 中不存在 mock-backend chunk。
  if (!import.meta.env.DEV) {
    return Promise.reject(
      new IpcError({ error: "NOT_DESKTOP", message: "请在桌面版中打开本软件（当前不是 Tauri 运行环境）。" }),
    );
  }
  if (!mockModule) mockModule = import("./mock-backend");
  return mockModule;
}

function toIpcError(err: unknown): IpcError {
  if (err instanceof IpcError) return err;
  if (err && typeof err === "object" && "error" in err && "message" in err) {
    return new IpcError(err as AppErrorPayload);
  }
  return new IpcError({
    error: "IPC_ERROR",
    message: typeof err === "string" ? err : err instanceof Error ? err.message : String(err),
  });
}

export async function invokeCommand<R>(
  command: string,
  payload?: unknown,
): Promise<R> {
  if (import.meta.env.DEV && !isTauriRuntime()) {
    const { mockInvoke } = await loadMock();
    try {
      return await mockInvoke<R>(command, payload);
    } catch (err: unknown) {
      throw toIpcError(err);
    }
  }
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    if (payload === undefined) {
      return await invoke<R>(command);
    }
    return await invoke<R>(command, { payload });
  } catch (err: unknown) {
    throw toIpcError(err);
  }
}

export async function subscribeAppEvents(
  handler: (event: AppEvent) => void,
): Promise<() => void> {
  if (import.meta.env.DEV && !isTauriRuntime()) {
    const { mockSubscribe } = await loadMock();
    return mockSubscribe(handler);
  }
  const { listen } = await import("@tauri-apps/api/event");
  const unlisten = await listen<AppEvent>("app_event", (ev) => {
    handler(ev.payload);
  });
  return unlisten;
}

/** Tauri v2 原生文件拖拽（仅 Tauri 运行时；浏览器预览返回空操作）。 */
export type NativeDragDrop =
  | { type: "enter"; paths: string[] }
  | { type: "over" }
  | { type: "drop"; paths: string[] }
  | { type: "leave" };

export async function subscribeNativeDragDrop(
  handler: (event: NativeDragDrop) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((ev) => {
    const p = ev.payload;
    if (p.type === "enter") handler({ type: "enter", paths: p.paths });
    else if (p.type === "over") handler({ type: "over" });
    else if (p.type === "drop") handler({ type: "drop", paths: p.paths });
    else handler({ type: "leave" });
  });
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
    return;
  }
  window.open(url, "_blank", "noopener,noreferrer");
}

export async function pickArchiveFiles(): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: true,
    title: "选择星露谷 Mod 压缩包",
    filters: [{ name: "Mod 压缩包", extensions: ["zip", "7z", "rar"] }],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickImageFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: false,
    title: "选择 Mod 封面头像",
    filters: [{ name: "图片", extensions: ["png", "jpg", "jpeg", "webp"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickDirectory(title = "选择目录"): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === "string" ? selected : null;
}

// ── Typed API Facade (Commands matching docs/IPC_CONTRACT.md · M0.1 · V1.1 · V1.1.1 · V1.2) ──

export const api = {
  // A. Health & Overview
  getHealth: () => invokeCommand<HealthStatus>("get_health"),
  getOverview: () => invokeCommand<OverviewResponse>("get_overview"),
  scanMods: (payload: ScanRequest) => invokeCommand<ScanResponse>("scan_mods", payload),
  detectGamePaths: () => invokeCommand<DetectedPaths>("detect_game_paths"),

  // B. Module 1: Asset Management
  listSuites: (payload: SuiteQuery) => invokeCommand<SuiteListResponse>("list_suites", payload),
  getSuiteDetail: (payload: SuiteKeyPayload) => invokeCommand<ModSuiteDetail>("get_suite_detail", payload),
  previewDisableImpact: (payload: DisableImpactRequest) =>
    invokeCommand<DisableImpactResponse>("preview_disable_impact", payload),
  toggleMods: (payload: ToggleModsRequest) => invokeCommand<ToggleModsResult>("toggle_mods", payload),
  listAllTags: () => invokeCommand<TagCount[]>("list_all_tags"),
  setSuiteTags: (payload: SetTagsRequest) => invokeCommand<string[]>("set_suite_tags", payload),
  createCategoryFolder: (payload: CreateCategoryRequest) =>
    invokeCommand<CategoryNode>("create_category_folder", payload),
  moveSuiteCategory: (payload: MoveCategoryRequest) =>
    invokeCommand<ModSuite>("move_suite_category", payload),
  uninstallSuites: (payload: UninstallRequest) => invokeCommand<JobReport>("uninstall_suites", payload),
  listTrash: () => invokeCommand<TrashEntry[]>("list_trash"),
  restoreTrash: (payload: TrashIdPayload) => invokeCommand<JobReport>("restore_trash", payload),
  purgeTrash: (payload: TrashIdPayload) => invokeCommand<SimpleOk>("purge_trash", payload),
  openPathInExplorer: (payload: PathPayload) => invokeCommand<SimpleOk>("open_path_in_explorer", payload),

  // C. Module 2: Dependencies & SMAPI Log Doctor
  getDependencyGraph: () => invokeCommand<DependencyGraphResponse>("get_dependency_graph"),
  listSmapiLogs: () => invokeCommand<SmapiLogFileSummary[]>("list_smapi_logs"),
  parseSmapiLog: (payload: SmapiLogRequest) => invokeCommand<SmapiLogReport>("parse_smapi_log", payload),

  // D. Module 3: Profiles, Saves & Launch
  listProfiles: () => invokeCommand<ModProfile[]>("list_profiles"),
  createProfile: (payload: CreateProfileRequest) => invokeCommand<ModProfile>("create_profile", payload),
  updateProfile: (payload: UpdateProfileRequest) => invokeCommand<ModProfile>("update_profile", payload),
  deleteProfile: (payload: ProfileIdPayload) => invokeCommand<SimpleOk>("delete_profile", payload),
  switchProfile: (payload: SwitchProfileRequest) =>
    invokeCommand<ProfileSwitchReport>("switch_profile", payload),
  listSaves: () => invokeCommand<SaveGameInfo[]>("list_saves"),
  backupSave: (payload: BackupSaveRequest) => invokeCommand<SaveBackupRecord>("backup_save", payload),
  listSaveBackups: (payload: OptionalSaveFolderPayload) =>
    invokeCommand<SaveBackupRecord[]>("list_save_backups", payload),
  restoreSaveBackup: (payload: SaveBackupIdPayload) =>
    invokeCommand<SimpleOk>("restore_save_backup", payload),
  launchGame: (payload: LaunchGameRequest) => invokeCommand<LaunchGameResult>("launch_game", payload),

  // E. Module 5: Dual-Track Updates, Staging, i18n Workshop & Vault
  setSuiteDefer: (payload: DeferSuiteRequest) => invokeCommand<ModSuite>("set_suite_defer", payload),
  getUpdateQueue: () => invokeCommand<UpdateQueueResponse>("get_update_queue"),
  listPairings: () => invokeCommand<TranslationPairing[]>("list_pairings"),
  discoverPairings: (payload: SuiteKeyPayload) =>
    invokeCommand<DiscoverPairingsResponse>("discover_pairings", payload),
  discoverPairingsBatch: (payload: BatchDiscoverRequest) =>
    invokeCommand<BatchDiscoverResponse>("discover_pairings_batch", payload),
  savePairing: (payload: SavePairingRequest) => invokeCommand<TranslationPairing>("save_pairing", payload),
  deletePairing: (payload: PairingIdPayload) => invokeCommand<SimpleOk>("delete_pairing", payload),
  exportPairings: () => invokeCommand<string>("export_pairings"),
  importPairings: (payload: ImportPairingsRequest) =>
    invokeCommand<ImportPairingsResponse>("import_pairings", payload),
  downloadAutoGithub: (payload: AutoGithubDownloadRequest) =>
    invokeCommand<DownloadBatchResult>("download_auto_github", payload),
  downloadNexusPremium: (payload: NexusPremiumDownloadRequest) =>
    invokeCommand<DownloadBatchResult>("download_nexus_premium", payload),
  ingestNxmUrl: (payload: NxmIngestRequest) => invokeCommand<StagingItem>("ingest_nxm_url", payload),
  registerNxmProtocol: () => invokeCommand<NxmStatus>("register_nxm_protocol"),
  unregisterNxmProtocol: () => invokeCommand<NxmStatus>("unregister_nxm_protocol"),
  listStaging: () => invokeCommand<StagingListResponse>("list_staging"),
  stageArchivePaths: (payload: StagePathsRequest) =>
    invokeCommand<StagingItem[]>("stage_archive_paths", payload),
  scanDownloadsFolder: (payload: ScanFolderRequest) =>
    invokeCommand<StagingItem[]>("scan_downloads_folder", payload),
  updateStagingItem: (payload: UpdateStagingRequest) =>
    invokeCommand<StagingItem>("update_staging_item", payload),
  removeStagingItem: (payload: StageIdPayload) => invokeCommand<SimpleOk>("remove_staging_item", payload),
  applyStaging: (payload: ApplyStagingRequest) =>
    invokeCommand<InstallJobReport>("apply_staging", payload),
  createVaultSnapshot: (payload: VaultSnapshotRequest) =>
    invokeCommand<VaultSnapshotSummary>("create_vault_snapshot", payload),
  listVaultSnapshots: () => invokeCommand<VaultSnapshotSummary[]>("list_vault_snapshots"),
  getI18nDiff: (payload: SuiteKeyPayload) => invokeCommand<I18nDiffResponse>("get_i18n_diff", payload),
  updateI18nEntry: (payload: UpdateI18nEntryRequest) =>
    invokeCommand<SimpleOk>("update_i18n_entry", payload),
  translateI18n: (payload: TranslateI18nRequest) =>
    invokeCommand<TranslateI18nResponse>("translate_i18n", payload),
  listJobs: () => invokeCommand<JobRecord[]>("list_jobs"),
  rollbackJob: (payload: JobIdPayload) => invokeCommand<JobReport>("rollback_job", payload),

  // F. Portable Settings
  getSettings: () => invokeCommand<SettingsPublic>("get_settings"),
  updateSettings: (payload: UpdateSettingsRequest) =>
    invokeCommand<SettingsPublic>("update_settings", payload),

  // G. Exclusive Option Groups & Playthrough Wizard (M0.1)
  listExclusiveGroups: () => invokeCommand<ExclusiveGroup[]>("list_exclusive_groups"),
  saveExclusiveGroup: (payload: SaveExclusiveGroupRequest) =>
    invokeCommand<ExclusiveGroup>("save_exclusive_group", payload),
  deleteExclusiveGroup: (payload: ExclusiveGroupIdPayload) =>
    invokeCommand<SimpleOk>("delete_exclusive_group", payload),
  selectExclusiveOption: (payload: SelectExclusiveOptionRequest) =>
    invokeCommand<ExclusiveSelectResult>("select_exclusive_option", payload),
  suggestExclusiveCandidates: (payload: SuggestExclusiveRequest) =>
    invokeCommand<ExclusiveCandidate[]>("suggest_exclusive_candidates", payload),
  createPlaythroughProfile: (payload: CreatePlaythroughRequest) =>
    invokeCommand<PlaythroughCreateResult>("create_playthrough_profile", payload),

  // H. Mod Avatars / Cover Thumbnails (M0.1)
  getAvatarBatch: (payload: SuiteKeysPayload) =>
    invokeCommand<Record<string, string>>("get_avatar_batch", payload),
  setSuiteAvatar: (payload: SetSuiteAvatarRequest) => invokeCommand<AvatarResult>("set_suite_avatar", payload),
  syncNexusThumbnails: (payload: SyncThumbnailsRequest) =>
    invokeCommand<SyncThumbnailsResult>("sync_nexus_thumbnails", payload),

  // I. Visual config.json Editor (M0.1)
  getModConfigs: (payload: SuiteKeyPayload) => invokeCommand<SuiteConfigsResponse>("get_mod_configs", payload),
  saveModConfig: (payload: SaveModConfigRequest) => invokeCommand<ModConfigFile>("save_mod_config", payload),
  restoreModConfigBackup: (payload: UniqueIdPayload) =>
    invokeCommand<ModConfigFile>("restore_mod_config_backup", payload),

  // J. V1.1 Aesthetic Asset Preview & Side-by-Side Style Comparison
  listSuitePreviewAssets: (payload: PreviewAssetsRequest) =>
    invokeCommand<SuitePreviewResponse>("list_suite_preview_assets", payload),
  readPreviewImages: (payload: ReadPreviewImagesRequest) =>
    invokeCommand<Record<string, string>>("read_preview_images", payload),
  getExclusiveComparison: (payload: ExclusiveGroupIdPayload) =>
    invokeCommand<ExclusiveComparisonResponse>("get_exclusive_comparison", payload),

  // K. V1.1 Beginner Guide, Personal Notes & Global Hotkey Radar
  getSuiteGuide: (payload: SuiteGuideRequest) => invokeCommand<SuiteGuideResponse>("get_suite_guide", payload),
  saveSuiteNote: (payload: SaveSuiteNoteRequest) => invokeCommand<SimpleOk>("save_suite_note", payload),
  listAllHotkeys: () => invokeCommand<GlobalHotkeysResponse>("list_all_hotkeys"),

  // L. V1.1.1 Online Nexus Search & Bundled Base+Translation Install
  searchNexusMods: (payload: NexusSearchRequest) => invokeCommand<NexusSearchResponse>("search_nexus_mods", payload),
  getNexusModBundle: (payload: NexusModIdPayload) => invokeCommand<NexusModBundleResponse>("get_nexus_mod_bundle", payload),
  installNexusBundle: (payload: InstallNexusBundleRequest) =>
    invokeCommand<InstallNexusBundleResponse>("install_nexus_bundle", payload),

  // M. V1.2 Batch Summary Sync, Chinese Translation & Update Changelogs
  syncSuiteSummaries: (payload: SyncSummariesRequest) =>
    invokeCommand<SyncSummariesResult>("sync_suite_summaries", payload),
  translateSuiteSummaries: (payload: TranslateSummariesRequest) =>
    invokeCommand<TranslateSummariesResult>("translate_suite_summaries", payload),
  saveSuiteSummaryZh: (payload: SaveSuiteSummaryZhRequest) =>
    invokeCommand<SimpleOk>("save_suite_summary_zh", payload),
  fetchSuiteChangelog: (payload: FetchChangelogRequest) =>
    invokeCommand<SuiteChangelogResponse>("fetch_suite_changelog", payload),
  translateSuiteChangelog: (payload: TranslateChangelogRequest) =>
    invokeCommand<SuiteChangelogResponse>("translate_suite_changelog", payload),

  // N. V1.3 SMAPI 官方兼容状态 · 缺前置一键装 · 日志分享
  translateCompatSummaries: (payload: TranslateCompatRequest) =>
    invokeCommand<TranslateCompatResult>("translate_compat_summaries", payload),
  resolveMissingDeps: () => invokeCommand<MissingDepsResponse>("resolve_missing_deps"),
  installMissingDeps: (payload: InstallMissingDepsRequest) =>
    invokeCommand<InstallMissingDepsResponse>("install_missing_deps", payload),
  uploadSmapiLog: (payload: UploadSmapiLogRequest) =>
    invokeCommand<UploadSmapiLogResponse>("upload_smapi_log", payload),
  // N. 更新流修复、合集配对标记、词条措辞采用与批量一键更新
  applyUpdatesBatch: (payload: ApplyUpdatesBatchRequest) =>
    invokeCommand<ApplyUpdatesBatchResponse>("apply_updates_batch", payload),
  markStagingPairingsUpToDate: (payload: MarkStagingPairingsRequest) =>
    invokeCommand<MarkStagingPairingsResult>("mark_staging_pairings_up_to_date", payload),
  adoptI18nWording: (payload: AdoptI18nWordingRequest) =>
    invokeCommand<AdoptI18nWordingResult>("adopt_i18n_wording", payload),
  markQueueDownloadWaiting: (payload: QueueDownloadTrackRequest) =>
    invokeCommand<SimpleOk>("mark_queue_download_waiting", payload),
  // P. V1.3 NPC Gallery & Aesthetic Edit Inspector
  listNpcs: () => invokeCommand<NpcListResponse>("list_npcs"),
  getNpcDetail: (payload: NpcDetailRequest) =>
    invokeCommand<NpcDetailResponse>("get_npc_detail", payload),
  // V1.4 批量撤销 · 闪退识别 · 闪退二分排查
  rollbackJobs: (payload: RollbackJobsRequest) => invokeCommand<RollbackJobsResult>("rollback_jobs", payload),
  getLastGameExit: () => invokeCommand<GameExitVerdict | null>("get_last_game_exit"),
  bisectPreview: (payload: BisectPreviewRequest) => invokeCommand<BisectPreview>("bisect_preview", payload),
  bisectStart: (payload: BisectStartRequest) => invokeCommand<BisectState>("bisect_start", payload),
  bisectStatus: () => invokeCommand<BisectState | null>("bisect_status"),
  bisectAnswer: (payload: BisectAnswerRequest) => invokeCommand<BisectState>("bisect_answer", payload),
  bisectRestoreSaves: () => invokeCommand<BisectState>("bisect_restore_saves"),
  bisectReport: () => invokeCommand<BisectReport>("bisect_report"),
  bisectFinish: (payload: BisectFinishRequest) => invokeCommand<BisectFinishResult>("bisect_finish", payload),
  // Q. NPC Look Selection & Built-in SMAPI Mod
  getNpcLookStatus: () => invokeCommand<NpcLookStatus>("get_npc_look_status"),
  installNpcLookMod: () => invokeCommand<NpcLookModActionResult>("install_npc_look_mod"),
  disableNpcLookMod: () => invokeCommand<NpcLookModActionResult>("disable_npc_look_mod"),
  getNpcLookSummary: () => invokeCommand<NpcLookSummaryResponse>("get_npc_look_summary"),
  getNpcLookCandidates: (payload: NpcDetailRequest) =>
    invokeCommand<NpcLookCandidatesResponse>("get_npc_look_candidates", payload),
  setNpcLookChoice: (payload: SetNpcLookChoiceRequest) =>
    invokeCommand<SetNpcLookChoiceResult>("set_npc_look_choice", payload),
  resetNpcLookChoices: (payload: ResetNpcLookChoicesRequest) =>
    invokeCommand<ResetNpcLookChoicesResult>("reset_npc_look_choices", payload),
  applyNpcLookSetToAll: (payload: ApplyNpcLookSetToAllRequest) =>
    invokeCommand<ApplyNpcLookSetToAllResult>("apply_npc_look_set_to_all", payload),
  // O. V1.5 从存档启动、不一致提醒处理与汉化总览
  launchForSave: (payload: LaunchForSaveRequest) =>
    invokeCommand<LaunchForSaveResponse>("launch_for_save", payload),
  resolveSaveProfileMismatch: (payload: ResolveSaveProfileMismatchRequest) =>
    invokeCommand<SimpleOk>("resolve_save_profile_mismatch", payload),
  getLocalizationOverview: () =>
    invokeCommand<LocalizationOverviewResponse>("get_localization_overview"),
  // S. V1.6 管家自更新（App Self-Update）
  getAppUpdateStatus: () =>
    invokeCommand<AppUpdateStatus>("get_app_update_status"),
  checkAppUpdate: (payload: CheckAppUpdateRequest = {}) =>
    invokeCommand<AppUpdateStatus>("check_app_update", payload),
  downloadAppUpdate: (payload: DownloadAppUpdateRequest = {}) =>
    invokeCommand<AppUpdateDownloadResult>("download_app_update", payload),
  cancelAppUpdateDownload: () =>
    invokeCommand<SimpleOk>("cancel_app_update_download"),
  applyAppUpdate: () =>
    invokeCommand<AppUpdateApplyResult>("apply_app_update"),
  rollbackAppUpdate: () =>
    invokeCommand<AppUpdateRollbackResult>("rollback_app_update"),
  skipAppUpdateVersion: (payload: SkipAppUpdateRequest) =>
    invokeCommand<AppUpdateStatus>("skip_app_update_version", payload),
  restartApp: () =>
    invokeCommand<SimpleOk>("restart_app"),
  // R. V1.6 进存档时的保护
  getSaveGuardStatus: () =>
    invokeCommand<SaveGuardStatusResponse>("get_save_guard_status"),
  inspectSaveMods: (payload: InspectSaveModsRequest) =>
    invokeCommand<SaveModsDetailResponse>("inspect_save_mods", payload),
  syncSaveGuard: (payload: SyncSaveGuardRequest = {}) =>
    invokeCommand<SyncSaveGuardResult>("sync_save_guard", payload),
  // Q. V1.6 启动加速与耗时体检
  listBootRuns: (payload: ListBootRunsRequest = {}) =>
    invokeCommand<BootRunListResponse>("list_boot_runs", payload),
  getBootRunDetail: (payload: BootRunDetailRequest = {}) =>
    invokeCommand<BootRunDetailResponse>("get_boot_run_detail", payload),
  previewBootOptimizations: () =>
    invokeCommand<BootOptimizationPreviewResponse>("preview_boot_optimizations"),
  applyBootOptimization: (payload: ApplyBootOptimizationRequest) =>
    invokeCommand<BootOptimizationActionResult>("apply_boot_optimization", payload),
  revertBootOptimization: (payload: RevertBootOptimizationRequest) =>
    invokeCommand<BootOptimizationActionResult>("revert_boot_optimization", payload),
};
