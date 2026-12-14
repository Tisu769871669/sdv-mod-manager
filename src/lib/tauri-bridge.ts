// SDV Mod Manager — Tauri v2 IPC Bridge
// 生产运行于 Tauri WebView2 时直接调用原生 Rust invoke / listen；
// 在纯浏览器预览/无头视觉验收模式下提供类型安全回退。

import type {
  AppErrorPayload,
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

export async function invokeCommand<R>(
  command: string,
  payload?: unknown,
): Promise<R> {
  if (!isTauriRuntime()) {
    throw new IpcError({
      error: "NON_TAURI_RUNTIME",
      message: `当前处于非 Tauri 预览环境，未连接原生后端（命令：${command}）`,
    });
  }
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    if (payload === undefined) {
      return await invoke<R>(command);
    }
    return await invoke<R>(command, { payload });
  } catch (err: unknown) {
    if (err && typeof err === "object" && "error" in err && "message" in err) {
      throw new IpcError(err as AppErrorPayload);
    }
    throw new IpcError({
      error: "IPC_ERROR",
      message: typeof err === "string" ? err : String(err),
    });
  }
}

export async function subscribeAppEvents(
  handler: (event: AppEvent) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const { listen } = await import("@tauri-apps/api/event");
  const unlisten = await listen<AppEvent>("app_event", (ev) => {
    handler(ev.payload);
  });
  return unlisten;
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

export async function pickDirectory(title = "选择目录"): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({ directory: true, multiple: false, title });
  return typeof selected === "string" ? selected : null;
}

// ── Typed API Facade (52 Commands matching docs/IPC_CONTRACT.md) ─────────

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
};
