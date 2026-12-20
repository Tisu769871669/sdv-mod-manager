// SDV Mod Manager — 浏览器预览模式的有状态内存 Mock 后端
// 仅在 !isTauriRuntime() 时由 tauri-bridge.ts 动态加载；Tauri 运行时 100% 走原生 invoke。
// 模拟 445 个 manifest 的真实中文玩家环境：中文分类目录、双轨汉化配对、依赖问题、SMAPI 日志等。

import type {
  AppErrorPayload,
  AvatarResult,
  CreatePlaythroughRequest,
  CompareSampleTile,
  ExclusiveCandidate,
  ExclusiveComparisonResponse,
  ExclusiveCompareMember,
  ExclusiveGroup,
  GlobalHotkeyEntry,
  InstallNexusBundleRequest,
  InstallNexusBundleResponse,
  NexusFileOption,
  NexusModBundleResponse,
  NexusModIdPayload,
  NexusSearchRequest,
  NexusSearchResponse,
  NexusSearchResultItem,
  NexusTranslationOption,
  GlobalHotkeysResponse,
  HotkeyConflictGroup,
  ModHotkeyItem,
  PreviewAssetGroup,
  PreviewAssetItem,
  PreviewAssetsRequest,
  ReadPreviewImagesRequest,
  SaveSuiteNoteRequest,
  SuiteGuideRequest,
  SuiteGuideResponse,
  SuitePreviewResponse,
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
  AppEventType,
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
  DependencyIssue,
  DependencyRef,
  DependentSummary,
  DepGraphEdge,
  DepGraphNode,
  DetectedPaths,
  DisableImpactRequest,
  DisableImpactResponse,
  DiscoverPairingsResponse,
  DownloadBatchResult,
  DualTrackStatus,
  HealthStatus,
  I18nComponentDiff,
  I18nDiffResponse,
  I18nEntryDiff,
  ImportPairingsRequest,
  ImportPairingsResponse,
  InstallActionResult,
  InstallJobReport,
  JobIdPayload,
  JobRecord,
  JobReport,
  LaunchGameRequest,
  LaunchGameResult,
  ModComponent,
  ModProfile,
  ModSuite,
  ModSuiteDetail,
  MoveCategoryRequest,
  NexusPremiumDownloadRequest,
  NxmIngestRequest,
  NxmStatus,
  OptionalSaveFolderPayload,
  OverviewResponse,
  PairingCandidate,
  PairingIdPayload,
  PathPayload,
  ProfileIdPayload,
  ProfileSwitchReport,
  QueueGroup,
  QueueItem,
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
  SmapiLogEntry,
  SmapiLogFileSummary,
  SmapiLogReport,
  SmapiLogRequest,
  StageIdPayload,
  StagePathsRequest,
  StagingItem,
  StagingListResponse,
  StagingRole,
  SuiteKeyPayload,
  SuiteListResponse,
  SuiteQuery,
  SwitchProfileRequest,
  TagCount,
  ToggleModsRequest,
  ToggleModsResult,
  TranslateI18nRequest,
  TranslateI18nResponse,
  TranslatedPreviewItem,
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
  ChangelogVersionBlock,
  FetchChangelogRequest,
  SaveSuiteSummaryZhRequest,
  SuiteChangelogResponse,
  SyncSummariesRequest,
  SyncSummariesResult,
  TranslateChangelogRequest,
  TranslateSummariesRequest,
  TranslateSummariesResult,
  ApplyUpdatesBatchRequest,
  ApplyUpdatesBatchResponse,
  MarkStagingPairingsRequest,
  MarkStagingPairingsResult,
  AdoptI18nWordingRequest,
  AdoptI18nWordingResult,
  QueueDownloadTrackRequest,
  QueueDownloadStatus,
  I18nWordingDiffItem,
  PendingReviewSummary,
  NpcDetailRequest,
  NpcDetailResponse,
  NpcListResponse,
  NpcLookCandidatesResponse,
  NpcLookCleanedChoice,
  NpcLookModActionResult,
  NpcLookStatus,
  NpcLookSummaryResponse,
  ResetNpcLookChoicesRequest,
  ResetNpcLookChoicesResult,
  ApplyNpcLookSetToAllRequest,
  ApplyNpcLookSetToAllResult,
  SetNpcLookChoiceRequest,
  SetNpcLookChoiceResult,
  InspectSaveModsRequest,
  SyncSaveGuardRequest,
  SaveUsedModItem,
  SaveModsDetailResponse,
  SaveGuardSaveSummary,
  SaveGuardStatusResponse,
  SyncSaveGuardResult,
  ListBootRunsRequest,
  BootRunListResponse,
  BootRunDetailRequest,
  BootRunDetailResponse,
  BootTimingBreakdown,
  BootStageTiming,
  BootModTimingAttribution,
  BootHealthAdvisory,
  BootRunSummary,
  BootRunDiff,
  BootOptimizationItemPreview,
  BootOptimizationPreviewResponse,
  ApplyBootOptimizationRequest,
  RevertBootOptimizationRequest,
  BootOptimizationActionResult,
} from "./ipc-types";
import {
  buildFillerSuites,
  CHANGELOG_NOTES,
  CHANGELOG_POOL,
  CHANGELOG_SEEDS,
  CORE_SUITES,
  GUIDE_SEEDS,
  I18N_POOL,
  mockNativeCnSummary,
  mockTranslateSummary,
  NEXUS_CATALOG,
  SUMMARY_ZH_SEEDS,
  type CompSeed,
  type NexusCatalogSeed,
  type SuiteSeed,
  type SummaryZhSource,
} from "./mock-seed";
import * as Stress from "./mock-stress";
import { version as APP_VERSION } from "../../package.json";
import { compatFor, compatMatches, mockLogIssues, resolveMissing, translateCompat } from "./mock-diag";
import type {
  InstallMissingDepsRequest,
  InstallMissingDepsResponse,
  MissingDepInstallResult,
  MissingDepsResponse,
  TranslateCompatRequest,
  TranslateCompatResult,
  UploadSmapiLogRequest,
  UploadSmapiLogResponse,
} from "./ipc-types";
import { buildingSvg, configFor, farmMapSvg, fashionSvg, iconSvg, NPC_LOOK, portraitSheetSvg, sceneSvg, toFields, uiSpriteSvg } from "./mock-extras";
import {
  findMockNpcLookSeed,
  mockGetNpcDetail,
  mockGetNpcLookCandidates,
  mockGetNpcLookStatus,
  mockGetNpcLookSummary,
  mockListNpcs,
  mockApplyLookSetToAll,
  mockCleanLookChoices,
  setMockLookUnavailable,
  setMockPortraitureState,
  mockAddHdFolder,
  mockRemoveHdFolder,
  mockComputeLinkedSetHd,
  mockHdOptionIds,
  mockHdOptionName,
  mockLookChoiceIsDefault,
  mockNormalizeHdId,
  mockPortraitureManaged,
  type MockNpcLookState,
} from "./mock-npcs";
import { mockBisect, mockBisectActive, mockCulpritEnabled, type BisectHost } from "./mock-bisect";
import type { GameExitVerdict, PortraitureSubFolderPlan, RollbackJobsRequest, RollbackJobsResult } from "./ipc-types";
import type {
  LaunchForSaveRequest,
  LaunchForSaveResponse,
  LocalizationOverviewResponse,
  ResolveSaveProfileMismatchRequest,
  SaveProfileMismatchNotice,
  VersionChangeCheck,
  AppUpdateReleaseInfo,
  AppUpdateStatus,
  CheckAppUpdateRequest,
  DownloadAppUpdateRequest,
  AppUpdateDownloadResult,
  AppUpdateApplyResult,
  AppUpdateRollbackResult,
  SkipAppUpdateRequest,
} from "./ipc-types";
import { boundSaveOf, buildLocalizationOverview, buildMismatch, buildVersionChange, countsAsDisabled, saveContentFor, saveRisks, syncNestedPaths, V15_SEEDS, type VersionScenario } from "./mock-v15";

// ─────────────────────────── helpers ───────────────────────────

const GAME_DIR = "D:\\steam\\steamapps\\common\\Stardew Valley";
const MODS_DIR = `${GAME_DIR}\\Mods`;
const SAVES_DIR = "C:\\Users\\Player\\AppData\\Roaming\\StardewValley\\Saves";
const LOG_DIR = "C:\\Users\\Player\\AppData\\Roaming\\StardewValley\\ErrorLogs";
const DATA_DIR = "E:\\Tools\\SDV-Mod-Manager\\data";
const SMAPI_VERSION = "4.5.2";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const iso = (minutesAgo = 0) => new Date(Date.now() - minutesAgo * 60_000).toISOString();
let seq = 1000;
const newId = (prefix: string) => `${prefix}_${Date.now().toString(36)}${(seq++).toString(36)}`;

function fail(error: string, message: string, details: unknown = null): never {
  const payload: AppErrorPayload = { error, message, details };
  throw payload;
}

function cmpVer(a: string | null | undefined, b: string | null | undefined): number {
  const pa = (a ?? "0").split(/[.-]/).map((x) => parseInt(x, 10) || 0);
  const pb = (b ?? "0").split(/[.-]/).map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

// ─────────────────────────── event bus ───────────────────────────

type Listener = (e: AppEvent) => void;
const listeners = new Set<Listener>();

/** NPC 外观：所在模组已停用的方案 id（与后端按启用的模组重新生成 looks.json 一致） */
function refreshLookAvailability(state: State) {
  const off = new Set<string>();
  for (const s of state.suites) {
    if (s.enabled_state !== "disabled") continue;
    if (s.nexus_mod_id) off.add(`nexus:${s.nexus_mod_id}`);
    for (const c of s.components) off.add(`uid:${c.unique_id}`);
  }
  setMockLookUnavailable(off);
  // V1.5 P 节：Portraiture 本体装没装、启没启用（PortraiturePlus 在 mock 里没装）
  const portraiture = state.suites.find((s) => s.components.some((c) => c.unique_id === "Platonymous.Portraiture"));
  setMockPortraitureState({ installed: !!portraiture, enabled: !!portraiture && portraiture.enabled_state !== "disabled" });
}
/** 启停模组后：重新生成外观列表，清理失效的选择并通知前端（与后端 sync_npc_looks_if_installed 一致） */
function syncLooks(state: State): NpcLookCleanedChoice[] {
  refreshLookAvailability(state);
  if (!state.npcLook.installed) return [];
  const cleaned = mockCleanLookChoices(state.npcLook);
  state.npcLook.cleanedChoices = cleaned;
  state.npcLook.looksGeneratedAt = iso();
  emit("npc_looks_updated", 5, 5, cleaned.length ? "已更新角色换装列表，有些失效的选择回到了默认" : "已更新角色换装列表", null, {
    generated_at: state.npcLook.looksGeneratedAt,
    cleaned_choices: cleaned,
  });
  return cleaned;
}

function emit(event_type: AppEventType, current: number, total: number, message: string, job_id: string | null = null, data: unknown = null) {
  const ev: AppEvent = { event_type, job_id, current, total, message, data, timestamp: new Date().toISOString() };
  for (const l of listeners) {
    try {
      l(ev);
    } catch {
      /* ignore listener errors */
    }
  }
}

export function mockSubscribe(handler: Listener): () => void {
  listeners.add(handler);
  return () => listeners.delete(handler);
}

// ─────────────────────────── state ───────────────────────────

interface I18nStore {
  file: string;
  zh_file: string;
  entries: I18nEntryDiff[];
}

interface UndoJob {
  undo: () => void;
}

interface State {
  suites: ModSuite[];
  extraCategories: Set<string>;
  pairings: TranslationPairing[];
  nextPairingId: number;
  i18n: Map<string, I18nStore>;
  profiles: ModProfile[];
  profileStates: Map<string, Record<string, boolean>>;
  activeProfileId: string | null;
  saves: SaveGameInfo[];
  backups: SaveBackupRecord[];
  staging: StagingItem[];
  trash: TrashEntry[];
  trashSuites: Map<string, ModSuite[]>;
  jobs: JobRecord[];
  undo: Map<string, UndoJob>;
  vault: VaultSnapshotSummary[];
  settings: SettingsPublic;
  nxmRegistered: boolean;
  gameRunning: boolean;
  lastScanAt: string;
  lastScanMs: number;
  lastCheckAt: string;
  brokenManifests: { rel_path: string; message: string }[];
  groups: Omit<ExclusiveGroup, "active_suite_key" | "conflict_suite_keys">[];
  customAvatars: Map<string, string>;
  cachedThumbs: Set<string>;
  configs: Map<string, { data: Record<string, unknown>; labels: Record<string, [string, string | null]>; backup: Record<string, unknown> | null }>;
  /** V1.1：用户中文笔记（suite_key → note） */
  notes: Map<string, string>;
  /** V1.1：已拉取的 Nexus 简介缓存 */
  nexusSummaries: Map<string, string>;
  /** V1.1：素材预览 asset_id → 生成参数 */
  assets: Map<string, AssetSpec>;
  /** V1.2：中文功能简介来源（文本本体存于 ModSuite.summary_zh） */
  summaryZhSource: Map<string, SummaryZhSource>;
  /** V1.2：已拉取的更新日志缓存 */
  changelogs: Map<string, ChangelogCache>;
  /** 免费账号队列下载进度追踪（source_key → 状态） */
  queueDownloadStates: Map<string, QueueDownloadStatus>;
  /** 安装任务保留旧中文时跳过的措辞差异缓存（job_id → 明细） */
  wordingDiffsByJob: Map<string, I18nWordingDiffItem[]>;
  /** NPC 外观选择与内置 SMAPI 模组状态 */
  npcLook: MockNpcLookState;
  /** V1.5：版本变化拦截（null = 指纹没变）、存档-方案不一致提醒、下次启动时「读的是哪个存档」 */
  v15: { versionChange: VersionChangeCheck | null; mismatch: SaveProfileMismatchNotice | null; nextLoadedSave: string | null };
  /** V1.6 S 节：管家自更新有状态模拟 */
  appUpdate: MockAppUpdateState;
}

interface MockAppUpdateState {
  currentVersion: string;
  remoteRelease: AppUpdateReleaseInfo | null;
  skippedVersion: string | null;
  lastCheckedAt: string | null;
  downloading: boolean;
  cancelRequested: boolean;
  downloadedVersion: string | null;
  downloadedPath: string | null;
  pendingRestart: boolean;
  pendingRestartVersion: string | null;
  restartReason: "upgrade" | "rollback" | null;
  canRollback: boolean;
  rollbackVersion: string | null;
  rollbackBackedUpAt: string | null;
  rollbackSettingsSnap: SettingsPublic | null;
  exeDirWritable: boolean;
  errorMode: "none" | "network_error" | "rate_limited" | "checksum_mismatch" | "digest_missing" | "file_locked" | "swap_broken" | "swap_broken_steps" | "restart_failed" | "restart_lock_timeout" | "rollback_rescue" | "rollback_bisect";
  /** 仅 Mock：强制「闪退排查进行中」（null = 看真实的排查状态） */
  bisectOverride: boolean | null;
  /** 仅 Mock：每一段下载进度的间隔（e2e 取消下载 / 截图进度条时调慢） */
  downloadStepMs: number;
  /** 仅 Mock：前端调过的 check_app_update（e2e 用来确认前端从不发 force=false 的自动检查） */
  checkCalls: { force: boolean }[];
}

interface ChangelogCache {
  source: SuiteChangelogResponse["source"];
  entries: ChangelogVersionBlock[];
  zh: string | null;
  fetched_at: string;
}

interface AssetSpec {
  suite_key: string;
  kind: string;
  group: string;
  subject: string;
  variant: string;
  pixel: boolean;
}

function compFromSeed(seed: CompSeed, suite: SuiteSeed, primary: boolean): ModComponent {
  const enabled = seed.enabled ?? true;
  const parts = seed.folder.split("/");
  const base = parts[parts.length - 1];
  const folder_name = enabled ? base : `.${base}`;
  parts[parts.length - 1] = folder_name;
  const raw = seed.rawKeys ?? (suite.nexus ? [`Nexus:${suite.nexus}`] : suite.github ? [`GitHub:${suite.github}`] : []);
  const isSub = seed.sub ?? false;
  const normalized = isSub
    ? []
    : suite.nexus
      ? [`Nexus:${suite.nexus}`, ...(suite.github ? [`GitHub:${suite.github}`] : [])]
      : suite.github
        ? [`GitHub:${suite.github}`]
        : [];
  const deps: DependencyRef[] = [];
  if (seed.cp) deps.push({ unique_id: seed.cp, minimum_version: null, is_required: true, is_content_pack_for: true, resolved_suite_key: null, status: "ok" });
  for (const d of seed.deps ?? []) {
    const dd = typeof d === "string" ? { id: d } : d;
    deps.push({
      unique_id: dd.id,
      minimum_version: dd.min ?? null,
      is_required: dd.req ?? true,
      is_content_pack_for: false,
      resolved_suite_key: null,
      status: "ok",
    });
  }
  const i18n = seed.i18n ?? 0;
  const zh = seed.zh ?? "none";
  return {
    unique_id: seed.id,
    name: seed.name ?? suite.name,
    author: seed.author ?? suite.author,
    installed_version: seed.ver ?? suite.ver,
    minimum_api_version: seed.minApi ?? (primary ? "4.0.0" : null),
    rel_path: `${suite.cat}/${parts.join("/")}`,
    folder_name,
    category: suite.cat,
    enabled,
    disk_bytes: (seed.kb ?? 120) * 1024 + (hash(seed.id) % 1024),
    raw_update_keys: raw,
    normalized_update_keys: normalized,
    is_subordinate: isSub,
    has_config: seed.config ?? false,
    has_i18n_default: i18n > 0,
    has_i18n_zh: i18n > 0 && zh !== "none",
    zh_files: i18n > 0 && zh !== "none" ? ["i18n/zh.json"] : [],
    zh_newer_than_manifest: zh === "newer",
    cjk_in_content_or_manifest: seed.cjk ?? false,
    dependencies: deps,
  };
}

function suiteKeyFor(seed: SuiteSeed, used: Set<string>): string {
  let key = seed.nexus ? `nexus:${seed.nexus}` : seed.github ? `github:${seed.github.toLowerCase()}` : `local:${seed.comps[0].id.toLowerCase()}`;
  if (used.has(key)) key = `local:${seed.comps[0].id.toLowerCase()}`;
  let k = key;
  let i = 2;
  while (used.has(k)) k = `${key}#${i++}`;
  used.add(k);
  return k;
}

function suiteFromSeed(seed: SuiteSeed, key: string): ModSuite {
  const components = seed.comps.map((c, i) => compFromSeed(c, seed, i === 0));
  const nexusUrl = seed.nexus ? `https://www.nexusmods.com/stardewvalley/mods/${seed.nexus}` : null;
  const latest = seed.latest ?? (seed.nexus || seed.github ? seed.ver : null);
  return {
    suite_key: key,
    display_name: seed.name,
    category: seed.cat,
    primary_unique_id: seed.comps[0].id,
    author: seed.author,
    installed_version: seed.ver,
    latest_version: latest,
    enabled_state: "enabled",
    enabled_count: 0,
    component_count: components.length,
    disk_bytes: 0,
    last_load_ms: seed.load ?? null,
    tags: seed.tags ? [...seed.tags] : [],
    has_base_update: false,
    update_source: seed.github && !seed.nexus ? "github" : seed.nexus ? "nexus" : null,
    nexus_mod_id: seed.nexus ?? null,
    github_repo: seed.github ?? null,
    base_url: nexusUrl ?? (seed.github ? `https://github.com/${seed.github}/releases` : null),
    base_direct_file_url: seed.fileId && seed.nexus ? `${nexusUrl}?tab=files&file_id=${seed.fileId}` : null,
    auto_downloadable: !!seed.github,
    priority_tier: seed.tier,
    localization_mode: seed.loc,
    dual_track_status: "untracked",
    direct_cn_risk: !!seed.directCn,
    deferred_until_translation: !!seed.defer,
    smapi_status: "unknown",
    smapi_message: null,
    compat: {
      status: "unknown", summary: null, summary_zh: null, explain_zh: "", broke_in: null, links: [],
      unofficial_version: null, unofficial_url: null, suggested_is_unofficial: false, has_unofficial_update: false, is_problem: false,
    },
    missing_dep_count: 0,
    smapi_log_error_count: 0,
    smapi_log_warning_count: 0,
    missing_zh_keys: 0,
    changed_en_keys: 0,
    components,
    translation_pairings: [],
    thumbnail_url: null,
    has_local_avatar: false,
    summary_zh: null,
  };
}

function buildI18n(comp: ModComponent, total: number, zh: CompSeed["zh"]): I18nStore {
  const entries: I18nEntryDiff[] = [];
  const prefix = comp.unique_id.split(".").pop()!.replace(/[^A-Za-z]/g, "").toLowerCase().slice(0, 10) || "mod";
  const h = hash(comp.unique_id);
  const missingRatio = zh === "full" ? 0 : zh === "partial" ? 0.06 + (h % 20) / 100 : zh === "newer" ? 0.02 : 1;
  const changedRatio = zh === "full" || zh === "none" ? 0 : 0.03;
  const sections = ["dialogue", "event", "item", "config", "mail", "quest", "npc", "shop"];
  for (let i = 0; i < total; i++) {
    const [en, cn] = I18N_POOL[(h + i * 7) % I18N_POOL.length];
    const r = ((h >>> (i % 16)) + i * 2654435761) % 1000 / 1000;
    const key = `${sections[(i + h) % sections.length]}.${prefix}.${String(i + 1).padStart(3, "0")}`;
    if (r < missingRatio) entries.push({ key, en_value: en, zh_value: null, status: "missing" });
    else if (r < missingRatio + changedRatio) entries.push({ key, en_value: en.replace(/\.$/, "!"), zh_value: cn, status: "changed_en" });
    else entries.push({ key, en_value: en, zh_value: cn, status: "translated" });
  }
  return { file: "i18n/default.json", zh_file: "i18n/zh.json", entries };
}

function poolTranslate(en: string): string {
  const exact = I18N_POOL.find(([e]) => e === en || e.replace(/\.$/, "!") === en);
  if (exact) return exact[1];
  return `【机翻】${en}`;
}

/** 汉化需要手动在 N 网选文件的 NPC 模组（作者没有把汉化上传为主文件） */
const RODNEY_SEED: SuiteSeed = {
  name: "Rodney O'Brien", cat: "[1]东斯卡普", author: "LemurKat", ver: "1.2.0", tier: "normal", loc: "overlay_translation", nexus: "20140",
  comps: [{ id: "LemurKat.Rodney.CP", folder: "ES Rodney O'Brien", kb: 5200, i18n: 60, zh: "partial", cp: "Pathoschild.ContentPatcher" }],
};

function createState(): State {
  const stress = Stress.stressEnabled();
  if (stress) for (const c of Stress.STRESS_CATALOG) if (!NEXUS_CATALOG.some((x) => x.id === c.id)) NEXUS_CATALOG.push(c);
  const core = stress ? [...CORE_SUITES, ...V15_SEEDS, ...Stress.STRESS_SUITES] : [...CORE_SUITES, ...V15_SEEDS];
  const coreManifests = core.reduce((n, s) => n + s.comps.length, 0);
  const seeds = [...core, RODNEY_SEED, ...buildFillerSuites(585, coreManifests)];
  const used = new Set<string>();
  const suites = seeds.map((s) => suiteFromSeed(s, suiteKeyFor(s, used)));
  const i18n = new Map<string, I18nStore>();
  seeds.forEach((seed, si) => {
    seed.comps.forEach((c, ci) => {
      if ((c.i18n ?? 0) > 0) {
        const comp = suites[si].components[ci];
        // 大文件按比例缩小采样，避免内存过大；保留真实总数感受
        i18n.set(comp.unique_id + "@" + comp.rel_path, buildI18n(comp, Math.min(c.i18n ?? 0, 260), c.zh));
      }
    });
  });

  const byName = (n: string) => suites.find((s) => s.display_name === n)!;
  const now = (m: number) => iso(m);
  const pairings: TranslationPairing[] = [];
  let pid = 1;
  const addPair = (suiteName: string, p: Omit<TranslationPairing, "id" | "suite_key">) => {
    const s = byName(suiteName);
    if (!s) return;
    pairings.push({ id: pid++, suite_key: s.suite_key, ...p });
  };
  addPair("Stardew Valley Expanded", {
    translation_kind: "nexus_overlay", source_type: "nexus", source_id: "15462", translation_unique_id: null,
    translation_name: "SVE 简体中文汉化修正补丁", translation_url: "https://www.nexusmods.com/stardewvalley/mods/15462",
    installed_version: "1.15.11-zh.2", latest_version: "1.15.12-zh.1", latest_file_id: 132188, latest_file_name: "SVE_zh_1.15.12.zip",
    updated_at: now(60 * 20), endorsements: 3840, verified_by_user: true, notes: "汉化组每次随本体 48 小时内跟进",
  });
  addPair("Rodney O'Brien", {
    translation_kind: "nexus_overlay", source_type: "nexus", source_id: "20188", translation_unique_id: null,
    translation_name: "Rodney O'Brien 中文汉化", translation_url: "https://www.nexusmods.com/stardewvalley/mods/20188",
    installed_version: "1.1.0", latest_version: "1.2.0", latest_file_id: null, latest_file_name: null,
    updated_at: now(60 * 30), endorsements: 210, verified_by_user: true, notes: "汉化放在「其他文件」里，需要手动挑",
  });
  addPair("East Scarp", {
    translation_kind: "nexus_overlay", source_type: "nexus", source_id: "16120", translation_unique_id: null,
    translation_name: "东斯卡普 East Scarp 中文汉化", translation_url: "https://www.nexusmods.com/stardewvalley/mods/16120",
    installed_version: "2.4.22", latest_version: "2.4.22", latest_file_id: 128001, latest_file_name: "EastScarp_CN_2.4.22.zip",
    updated_at: now(60 * 24 * 12), endorsements: 1260, verified_by_user: true, notes: "",
  });
  addPair("Ridgeside Village", {
    translation_kind: "standalone_mod", source_type: "nexus", source_id: "12008", translation_unique_id: "Yuki.RSVChinese",
    translation_name: "里村 Ridgeside Village 简体中文汉化", translation_url: "https://www.nexusmods.com/stardewvalley/mods/12008",
    installed_version: "2.5.16", latest_version: "2.5.17", latest_file_id: 131902, latest_file_name: "RSV_Chinese_2.5.17.zip",
    updated_at: now(60 * 30), endorsements: 2905, verified_by_user: true, notes: "独立 UniqueID，安装顺序：本体 → 汉化",
  });
  addPair("Sunberry Village", {
    translation_kind: "nexus_overlay", source_type: "nexus", source_id: "18220", translation_unique_id: null,
    translation_name: "阳莓村 Sunberry Village 汉化", translation_url: "https://www.nexusmods.com/stardewvalley/mods/18220",
    installed_version: "1.0.6", latest_version: "1.0.6", latest_file_id: 126700, latest_file_name: "SBV_zh_1.0.6.zip",
    updated_at: now(60 * 24 * 40), endorsements: 640, verified_by_user: false, notes: "本体已更新 1.0.7，汉化尚未跟进",
  });
  addPair("Atelier Cauldron", {
    translation_kind: "standalone_mod", source_type: "nexus", source_id: "23110", translation_unique_id: "wildflour.AtelierChinese.CP",
    translation_name: "[CP] Atelier Cauldron Chinese Translation Pack", translation_url: "https://www.nexusmods.com/stardewvalley/mods/23110",
    installed_version: "2.0", latest_version: "2.0", latest_file_id: 120044, latest_file_name: null,
    updated_at: now(60 * 24 * 60), endorsements: 210, verified_by_user: true, notes: "",
  });
  addPair("UI Info Suite 2", {
    translation_kind: "github_overlay", source_type: "github", source_id: "sdv-zh/UIInfoSuite2-zh", translation_unique_id: null,
    translation_name: "UI Info Suite 2 中文补全", translation_url: "https://github.com/sdv-zh/UIInfoSuite2-zh/releases",
    installed_version: "2.3.6", latest_version: "2.3.7", latest_file_id: null, latest_file_name: "UIInfoSuite2-zh-2.3.7.zip",
    updated_at: now(60 * 5), endorsements: 0, verified_by_user: true, notes: "",
  });
  addPair("Sophia - East Scarp NPC", {
    translation_kind: "nexus_overlay", source_type: "nexus", source_id: "16121", translation_unique_id: null,
    translation_name: "东斯卡普 Sophia 中文", translation_url: "https://www.nexusmods.com/stardewvalley/mods/16121",
    installed_version: "1.4.0", latest_version: "1.4.0", latest_file_id: 120400, latest_file_name: null,
    updated_at: now(60 * 24 * 90), endorsements: 188, verified_by_user: true, notes: "",
  });

  // profiles
  const current: Record<string, boolean> = {};
  for (const s of suites) for (const c of s.components) current[c.unique_id] = c.enabled;
  const vanillaPlus: Record<string, boolean> = {};
  const sveOnly: Record<string, boolean> = {};
  for (const s of suites)
    for (const c of s.components) {
      vanillaPlus[c.unique_id] = s.priority_tier !== "expansion" && !["[2]NPC扩充"].includes(s.category) && c.enabled;
      sveOnly[c.unique_id] = !["[1]东斯卡普", "[1]里村", "[1]阳莓村"].includes(s.category) && c.enabled;
    }
  const count = (st: Record<string, boolean>) => {
    const v = Object.values(st);
    return { en: v.filter(Boolean).length, dis: v.filter((x) => !x).length };
  };
  const mkProfile = (id: string, name: string, description: string, color: string, st: Record<string, boolean>, bound: string | null, ago: number): ModProfile => {
    const c = count(st);
    return {
      id, name, description, color, bound_save_folder: bound, enabled_count: c.en, disabled_count: c.dis,
      is_active: false, created_at: now(ago), updated_at: now(Math.floor(ago / 3)),
    };
  };
  const profiles = [
    mkProfile("profile_full", "全量扩展 · 主存档", "SVE + 东斯卡普 + 里村 + 阳莓村 全开，日常主力档", "#2f6b4f", current, "Sunflower_352718935", 60 * 24 * 41),
    mkProfile("profile_vanilla", "原版+功能 · 纯净档", "关闭所有大型扩展与 NPC，保留功能性与美化", "#2e6699", vanillaPlus, "Riverside_418820771", 60 * 24 * 18),
    mkProfile("profile_sve", "SVE 单开测试", "仅保留 SVE 系列，用于排查兼容问题", "#c98324", sveOnly, "Sunflower_352718935", 60 * 24 * 3),
  ];
  profiles[0].is_active = true;
  const profileStates = new Map<string, Record<string, boolean>>([
    ["profile_full", current],
    ["profile_vanilla", vanillaPlus],
    ["profile_sve", sveOnly],
  ]);

  const saves: SaveGameInfo[] = [
    {
      folder_name: "Sunflower_352718935", path: `${SAVES_DIR}\\Sunflower_352718935`, farm_name: "向日葵农场", farmer_name: "小麦",
      days_played: 412, game_version: "1.6.15", size_bytes: 9_812_440, last_played_at: now(60 * 26), backup_count: 0, bound_profile_ids: ["profile_full"],
    },
    {
      folder_name: "Riverside_418820771", path: `${SAVES_DIR}\\Riverside_418820771`, farm_name: "溪谷农场", farmer_name: "晴空",
      days_played: 87, game_version: "1.6.15", size_bytes: 3_402_118, last_played_at: now(60 * 24 * 6), backup_count: 0, bound_profile_ids: ["profile_vanilla"],
    },
    // V1.5 F3：没有绑定任何方案的存档（从它开始游戏会提示把当前方案绑定给它）
    {
      folder_name: "Moonlight_520131400", path: `${SAVES_DIR}\\Moonlight_520131400`, farm_name: "月光农场", farmer_name: "小月",
      days_played: 23, game_version: "1.6.15", size_bytes: 1_204_552, last_played_at: now(60 * 24 * 15), backup_count: 0, bound_profile_ids: [],
    },
  ];
  const backups: SaveBackupRecord[] = [
    { backup_id: "bk_1", save_folder: saves[0].folder_name, farm_name: saves[0].farm_name, label: "启动前自动备份", archive_path: `${DATA_DIR}\\save_backups\\Sunflower_352718935\\20261213-2140.zip`, size_bytes: 2_210_400, created_at: now(60 * 26 + 2) },
    { backup_id: "bk_2", save_folder: saves[0].folder_name, farm_name: saves[0].farm_name, label: "更新 SVE 1.15.11 前", archive_path: `${DATA_DIR}\\save_backups\\Sunflower_352718935\\20261210-1922.zip`, size_bytes: 2_180_002, created_at: now(60 * 24 * 4 + 300) },
    { backup_id: "bk_3", save_folder: saves[0].folder_name, farm_name: saves[0].farm_name, label: "第二年春 · 手动", archive_path: `${DATA_DIR}\\save_backups\\Sunflower_352718935\\20261201-0850.zip`, size_bytes: 2_002_118, created_at: now(60 * 24 * 13 + 30) },
    { backup_id: "bk_4", save_folder: saves[1].folder_name, farm_name: saves[1].farm_name, label: "启动前自动备份", archive_path: `${DATA_DIR}\\save_backups\\Riverside_418820771\\20261208-2010.zip`, size_bytes: 802_990, created_at: now(60 * 24 * 6 + 3) },
  ];
  for (const s of saves) s.backup_count = backups.filter((b) => b.save_folder === s.folder_name).length;

  const settings: SettingsPublic = {
    game_dir: GAME_DIR,
    mods_dir: MODS_DIR,
    saves_dir: SAVES_DIR,
    downloads_dir: "C:\\Users\\Player\\Downloads",
    watch_downloads: true,
    seven_zip_path: "C:\\Program Files\\7-Zip\\7z.exe",
    has_nexus_api_key: true,
    nexus_account_mode: "free",
    has_github_token: false,
    llm_base_url: "https://api.deepseek.com/v1",
    llm_model: "deepseek-chat",
    has_llm_api_key: true,
    ollama_base_url: "http://127.0.0.1:11434",
    ollama_model: "qwen2.5:7b",
    default_i18n_strategy: "merge_missing",
    preserve_config_json: true,
    auto_backup_save_on_launch: true,
    launch_args: "",
    default_new_mod_category: "[1]功能性",
    auto_install_nxm_ready: false,
    auto_check_app_update: true,
  };

  const st: State = {
    suites,
    extraCategories: new Set(["[9]待整理"]),
    pairings,
    nextPairingId: pid,
    i18n,
    profiles,
    profileStates,
    activeProfileId: "profile_full",
    saves,
    backups,
    staging: [],
    trash: [],
    trashSuites: new Map(),
    jobs: [],
    undo: new Map(),
    vault: [
      { snapshot_id: "vault_20261210", label: "SVE 1.15.11 升级前里程碑", source: "manager_vault", mod_count: 445, file_count: 1388, size_bytes: 41_200_330, created_at: now(60 * 24 * 4 + 320), path: `${DATA_DIR}\\vault\\20261210-1920` },
      { snapshot_id: "vault_20261201", label: "第二年春 稳定版", source: "manager_vault", mod_count: 438, file_count: 1342, size_bytes: 39_880_120, created_at: now(60 * 24 * 13 + 40), path: `${DATA_DIR}\\vault\\20261201-0848` },
      { snapshot_id: "legacy_20260915", label: "SDVModTool 自动快照", source: "sdvmodtool_legacy", mod_count: 402, file_count: 1190, size_bytes: 33_120_400, created_at: "2026-09-15T12:20:00Z", path: "E:\\Tools\\SDVModTool\\vault\\2026-09-15" },
      { snapshot_id: "legacy_20260801", label: "SDVModTool 1.6 迁移前", source: "sdvmodtool_legacy", mod_count: 371, file_count: 1022, size_bytes: 29_040_220, created_at: "2026-08-01T03:05:00Z", path: "E:\\Tools\\SDVModTool\\vault\\2026-08-01" },
    ],
    settings,
    nxmRegistered: false,
    gameRunning: false,
    lastScanAt: now(3),
    lastScanMs: 340,
    lastCheckAt: now(42),
    brokenManifests: [{ rel_path: "[1]功能性/OldHUD (broken)", message: "manifest.json 第 7 行：缺少 UniqueID 字段" }],
    groups: [],
    customAvatars: new Map(),
    cachedThumbs: new Set(),
    configs: new Map(),
    notes: new Map(),
    nexusSummaries: new Map(),
    assets: new Map(),
    summaryZhSource: new Map(),
    changelogs: new Map(),
    queueDownloadStates: new Map(),
    wordingDiffsByJob: new Map(),
    npcLook: {
      installed: true,
      enabled: true,
      installedVersion: "1.2.1",
      bundledVersion: "1.2.1",
      looksGeneratedAt: now(5),
      choices: new Map([
        ["Abigail", { portrait: "nexus:21356", sprite: null }],
        ["Alissa", { portrait: "nexus:7286", sprite: "nexus:7286" }],
      ]),
      cleanedChoices: [],
    },
    v15: { versionChange: null, mismatch: null, nextLoadedSave: null },
    appUpdate: initialAppUpdate(),
  };

  // V1.2：中文功能简介（预置机翻 / 手动 / 原版中文；原生中文 Mod 自动识别为 manifest_cn）
  for (const s of suites) {
    const seed = SUMMARY_ZH_SEEDS[s.display_name];
    if (seed) {
      s.summary_zh = seed.zh;
      st.summaryZhSource.set(s.suite_key, seed.source);
    } else if (s.localization_mode === "native_cn") {
      s.summary_zh = mockNativeCnSummary(s.display_name, s.category);
      st.summaryZhSource.set(s.suite_key, "manifest_cn");
    }
  }
  // V1.2：SVE / Content Patcher 预置已缓存的更新日志
  for (const name of Object.keys(CHANGELOG_SEEDS)) {
    const s = suites.find((x) => x.display_name === name);
    if (s) st.changelogs.set(s.suite_key, buildChangelog(s));
  }

  // 封面：核心 Mod 已有 Nexus 缩略图 URL（演示用 SVG data URL），部分已缓存到本地
  suites.forEach((s, i) => {
    if (s.nexus_mod_id && (i < CORE_SUITES.length || hash(s.suite_key) % 100 < 62)) {
      s.thumbnail_url = sceneSvg(s.suite_key);
      if (i % 3 === 0) st.cachedThumbs.add(s.suite_key);
    }
  });
  // 互斥单选组：与 Rust 后端一致自动播种 farm_maps / greenhouses / ui_themes
  // （Grandpa's Farm 与 Frontier Farm 同时启用 → 冲突演示）
  const keyOf = (n: string) => suites.find((s) => s.display_name === n)?.suite_key;
  const keysOf = (ns: string[]) => ns.map(keyOf).filter((k): k is string => !!k);
  st.groups.push({
    id: "farm_maps", name: "农场地图", description: "同一存档只能使用一张自定义农场地图，多张同时启用会互相覆盖", icon: "map",
    allow_none: true, is_builtin: true,
    member_suite_keys: keysOf(["Grandpa's Farm", "Frontier Farm", "Immersive Farm 2 Remastered", "Lumisteria Mountain Farm"]),
  });
  st.groups.push({
    id: "greenhouses", name: "温室地图", description: "整张替换 Maps/Greenhouse 的温室地图只能启用一个", icon: "sparkles",
    allow_none: true, is_builtin: true,
    member_suite_keys: keysOf(["Crystal Greenhouse Remastered", "Bigger Greenhouse Expansion"]),
  });
  st.groups.push({
    id: "ui_themes", name: "UI 美化", description: "替换 LooseSprites/Cursors、菜单贴图的界面主题只能启用一套", icon: "palette",
    allow_none: true, is_builtin: true,
    member_suite_keys: keysOf(["Vintage Interface v2", "Overgrown Flowery Interface"]),
  });
  const recolor = ["DaisyNiko's Earthy Recolor", "Vibrant Pastoral Recolor"].map(keyOf).filter((k): k is string => !!k);
  st.groups.push({
    id: "group_recolor", name: "地图重色调", description: "全局地图色调美化包只能选一个", icon: "palette",
    allow_none: true, is_builtin: false, member_suite_keys: recolor,
  });

  // V1.1：人物立绘互斥组（DSV 已启用；SCC / Nyapu 待选） → 立绘矩阵并排对比演示
  st.groups.push({
    id: "group_portraits", name: "人物立绘", description: "整套替换 Portraits/ 的立绘包只能启用一套，多套同时启用会互相覆盖", icon: "portrait",
    allow_none: true, is_builtin: false,
    member_suite_keys: keysOf(["Diverse Stardew Valley (DSV)", "Seasonal Cute Characters (SCC)", "Nyapu's Portraits"]),
  });

  // 回收站
  const trashed = suiteFromSeed(
    { name: "Ferngill Simple Economy", cat: "[1]功能性", author: "paulsteele", ver: "1.9.2", tier: "normal", loc: "builtin_i18n", nexus: "21414", comps: [{ id: "paulsteele.fse", folder: "FerngillSimpleEconomy", kb: 980, i18n: 10, zh: "full" }] },
    "nexus:21414",
  );
  const trashed2 = suiteFromSeed(
    { name: "Hats Won't Mess Up Hair", cat: "[1]美化", author: "Hime", ver: "1.2.0", tier: "cosmetic", loc: "untranslated", nexus: "10014", comps: [{ id: "Hime.HatsHair", folder: "[CP] Hats Won't Mess Up Hair", kb: 4200, cp: "Pathoschild.ContentPatcher" }] },
    "nexus:10014",
  );
  for (const [s, ago] of [[trashed, 60 * 24 * 2], [trashed2, 60 * 24 * 9]] as const) {
    const job_id = newId("job");
    const trash_id = newId("trash");
    st.trash.push({
      trash_id, job_id, suite_key: s.suite_key, display_name: s.display_name, original_category: s.category,
      original_paths: s.components.map((c) => `${MODS_DIR}\\${c.rel_path.replace(/\//g, "\\")}`),
      size_bytes: s.components.reduce((n, c) => n + c.disk_bytes, 0), deleted_at: now(ago),
    });
    st.trashSuites.set(trash_id, [s]);
    st.jobs.push({
      job_id, job_type: "uninstall", summary: `软卸载「${s.display_name}」至回收站`, affected_count: s.components.length,
      status: "completed", can_rollback: false, duration_ms: 180, created_at: now(ago), details_json: null,
    });
  }

  if (stress) applyStress(st);
  refreshAll(st);
  applyV15Scenario(st);
  seedJobs(st);
  seedStaging(st);
  if (stress) applyStressLate(st);
  return st;
}

/**
 * V1.5 演示开关：localStorage["sdv.mock.v15"] = '{"version_change":"game_only","mismatch":true}'
 * （version_change 可选 game_only / smapi_only / both / unknown）。默认全关，常规 e2e 数据不受影响。
 */
function applyV15Scenario(st: State) {
  let cfg: { version_change?: VersionScenario; mismatch?: boolean } = {};
  try {
    cfg = JSON.parse((typeof localStorage !== "undefined" && localStorage.getItem("sdv.mock.v15")) || "{}");
  } catch {
    cfg = {};
  }
  if (cfg.version_change) st.v15.versionChange = buildVersionChange(cfg.version_change, st.suites);
  if (cfg.mismatch) {
    const active = st.profiles.find((x) => x.id === st.activeProfileId) ?? null;
    const sv = st.saves.find((x) => x.bound_profile_ids.length > 0 && !(active && x.bound_profile_ids.includes(active.id)));
    if (sv) st.v15.mismatch = buildMismatch(sv, active, st.profiles);
  }
}

/** 极端数据（src/lib/mock-stress.ts）：长名字 / 长路径 / 长文件名，供窄窗口布局回归使用 */
function applyStress(st: State) {
  for (const [name, translation_name, translation_url, latest_file_name] of Stress.STRESS_PAIRINGS) {
    const s = st.suites.find((x) => x.display_name === name);
    if (!s) continue;
    st.pairings.push({
      id: st.nextPairingId++, suite_key: s.suite_key, translation_kind: "nexus_overlay", source_type: translation_url.includes("github") ? "github" : "nexus",
      source_id: "29101", translation_unique_id: null, translation_name, translation_url,
      installed_version: "2.0.6", latest_version: name.includes("Fisher") ? "2.0.7-beta.20261215" : "2.0.6", latest_file_id: 990101, latest_file_name,
      updated_at: iso(60 * 24 * 2), endorsements: 999_999, verified_by_user: true, notes: `${Stress.LONG_ZH}，${Stress.NO_SPACE}`,
    });
  }
  const p = st.profiles[0];
  p.name = Stress.STRESS_PROFILE_NAME;
  p.description = `${Stress.LONG_ZH}；${Stress.NO_SPACE}`;
  st.saves[0].farm_name = Stress.STRESS_FARM_NAME;
  st.saves[0].farmer_name = "超长农夫名字测试用小麦同学";
  st.saves.push({
    folder_name: Stress.STRESS_SAVE_FOLDER, path: `${st.settings.saves_dir}\\${Stress.STRESS_SAVE_FOLDER}`, farm_name: Stress.NO_SPACE, farmer_name: Stress.LONG_AUTHOR,
    days_played: 9999, game_version: "1.6.15", size_bytes: 999_999_999, last_played_at: iso(60 * 24 * 400), backup_count: 0, bound_profile_ids: [],
  });
  st.backups.unshift({ backup_id: "bk_stress", save_folder: st.saves[0].folder_name, farm_name: Stress.STRESS_FARM_NAME, label: `${Stress.LONG_ZH} · ${Stress.NO_SPACE}`, archive_path: `${Stress.STRESS_DIR}\\save_backups\\${Stress.STRESS_ARCHIVE}`, size_bytes: 2_210_400_000, created_at: iso(60) });
  st.settings.game_dir = Stress.STRESS_DIR.replace(/\\Mods$/, "");
  st.settings.mods_dir = Stress.STRESS_DIR;
  st.settings.downloads_dir = `C:\\Users\\${Stress.LONG_AUTHOR}\\Downloads\\${Stress.NO_SPACE}`;
  st.vault[0].label = `${Stress.LONG_ZH} · ${Stress.NO_SPACE}`;
  st.vault[0].path = `${Stress.STRESS_DIR}\\vault\\${Stress.NO_SPACE}`;
  st.trash[0].display_name = `[CP]${Stress.NO_SPACE}`;
  st.trash[0].original_paths = [`${Stress.STRESS_DIR}\\[CP] ${Stress.NO_SPACE}\\assets\\${Stress.NO_SPACE}`];
  st.brokenManifests.push({ rel_path: `${Stress.LONG_CATEGORY}/${Stress.NO_SPACE} (broken)`, message: `manifest.json 第 7 行：${Stress.NO_SPACE} 不是合法的 UniqueID` });
}

function applyStressLate(st: State) {
  st.jobs.unshift({ job_id: newId("job"), job_type: "install", summary: Stress.STRESS_JOB, affected_count: 9999, status: "completed", can_rollback: false, duration_ms: 99_999_999, created_at: iso(1), details_json: null });
  const s = st.suites.find((x) => x.display_name === "[CP] HXW Farmers Market Fisher Butcher Set")!;
  const dl = st.settings.downloads_dir;
  st.staging.push(
    mkStage({ filename: Stress.STRESS_ARCHIVE, source_path: `${dl}\\${Stress.STRESS_ARCHIVE}`, size_bytes: 9_999_999_999, role: "base_update", matched_suite_key: s.suite_key, matched_suite_name: s.display_name, target_category: s.category, detected_version: "1.0.4", manifests_found: [s.primary_unique_id], zh_files_found: [], nested_flattened: true, direct_cn_warning: false, target_dirs: s.components.map((c) => c.rel_path), status: "ready", conflict_note: `${Stress.LONG_ZH}；${Stress.NO_SPACE}` }),
    mkStage({ filename: `${Stress.NO_SPACE}-ChineseTranslation-1.15.12-beta.zip`, source_path: `${dl}\\${Stress.NO_SPACE}.zip`, size_bytes: 12_345, role: "new_mod", matched_suite_key: null, matched_suite_name: null, target_category: null, detected_version: "1.15.12-beta.20261215+build.987654", manifests_found: [`${Stress.LONG_AUTHOR}.${Stress.NO_SPACE}`], zh_files_found: [`[CP] ${Stress.NO_SPACE}/i18n/zh.json`], nested_flattened: false, direct_cn_warning: true, target_dirs: [], status: "needs_review", conflict_note: null }),
  );
  reorderStaging(st);
}

/** 徽标计数抬到四位数（只影响显示用的计数） */
function stressCounts(o: OverviewResponse): OverviewResponse {
  if (!Stress.stressEnabled()) return o;
  const c = o.counts;
  const B = Stress.STRESS_BADGE;
  Object.assign(c, { total_suites: B, base_updatable: B, staged_archives: B, missing_deps_count: B, smapi_error_count: B, overlay_unpaired: B, trash_count: B, paired_translations: B, compat_broken_count: B, compat_unofficial_count: B });
  return o;
}

function seedJobs(st: State) {
  const push = (j: Omit<JobRecord, "job_id">, undo?: () => void) => {
    const job_id = newId("job");
    st.jobs.push({ job_id, ...j });
    if (undo) st.undo.set(job_id, { undo });
  };
  const sve = st.suites.find((s) => s.display_name === "Stardew Valley Expanded")!;
  push({ job_type: "install", summary: "事务安装 3 项：SVE 1.15.11 + 汉化补丁 + Grandpa's Farm", affected_count: 3, status: "completed", can_rollback: true, duration_ms: 8420, created_at: iso(60 * 24 * 4 + 310), details_json: JSON.stringify({
    backup: `${DATA_DIR}\\backups\\job_sve_1_15_11.zip`,
    changelogs: [
      {
        suite_key: sve.suite_key, display_name: sve.display_name, from_version: "1.15.10", to_version: "1.15.11",
        bullets: [
          "Added 4 new heart events for Sophia and Victor.",
          "Fixed Highlands cave lighting at night.",
          "Fixed a Joja route softlock in the abandoned JojaMart.",
          "Updated for Stardew Valley 1.6.14.",
        ],
        summary_zh: "- 为 Sophia 与 Victor 新增 4 段心事件\n- 修复高地洞穴夜间光照\n- 修复废弃 Joja 超市中 Joja 路线卡关的问题\n- 适配星露谷 1.6.14",
      },
      {
        suite_key: st.suites.find((s) => s.display_name === "Grandpa's Farm")?.suite_key ?? "nexus:grandpa", display_name: "Grandpa's Farm", from_version: "1.3.3", to_version: "1.3.4",
        bullets: ["Fixed greenhouse warp position.", "Fixed a missing tile near the river."],
        summary_zh: null,
      },
    ],
  }) }, () => {
    sve.installed_version = "1.15.10";
  });
  push({ job_type: "switch_profile", summary: "切换预设「全量扩展 · 主存档」：+86 启用 / -3 禁用", affected_count: 89, status: "completed", can_rollback: true, duration_ms: 412, created_at: iso(60 * 26 + 5), details_json: null }, () => undefined);
  push({ job_type: "toggle", summary: "禁用 2 个组件：CJB Cheats Menu、CJB Item Spawner", affected_count: 2, status: "completed", can_rollback: true, duration_ms: 34, created_at: iso(60 * 25), details_json: null }, () => {
    for (const s of st.suites) if (s.display_name.startsWith("CJB")) s.components.forEach((c) => setCompEnabled(c, true));
  });
  push({ job_type: "translate", summary: "机翻补全 Lookup Anything 42 条缺失词条（DeepSeek）", affected_count: 42, status: "completed", can_rollback: true, duration_ms: 12800, created_at: iso(60 * 8), details_json: null }, () => undefined);
  push({ job_type: "move_category", summary: "移动「Better Junimos」→ [1]功能性", affected_count: 1, status: "completed", can_rollback: true, duration_ms: 22, created_at: iso(60 * 3), details_json: null }, () => undefined);
  push({ job_type: "rollback", summary: "回滚：安装 Unlockable Bundles 2.4.5（加载报错）", affected_count: 1, status: "completed", can_rollback: false, duration_ms: 640, created_at: iso(60 * 24 * 7), details_json: null });
  push({ job_type: "install", summary: "事务安装 1 项：Unlockable Bundles 2.4.5", affected_count: 1, status: "rolled_back", can_rollback: false, duration_ms: 2100, created_at: iso(60 * 24 * 7 + 20), details_json: null });
  st.jobs.sort((a, b) => b.created_at.localeCompare(a.created_at));
}

function seedStaging(st: State) {
  const sve = st.suites.find((s) => s.display_name === "Stardew Valley Expanded")!;
  const rsv = st.suites.find((s) => s.display_name === "Ridgeside Village")!;
  const svo = st.suites.find((s) => s.display_name === "Seasonal Villager Outfits")!;
  const dl = st.settings.downloads_dir;
  st.staging = [
    mkStage({ filename: "Stardew Valley Expanded-3753-1-15-12-1734100000.zip", source_path: `${dl}\\Stardew Valley Expanded-3753-1-15-12-1734100000.zip`, size_bytes: 196_220_400, role: "base_update", matched_suite_key: sve.suite_key, matched_suite_name: sve.display_name, target_category: sve.category, detected_version: "1.15.12", manifests_found: ["FlashShifter.SVECode", "FlashShifter.StardewValleyExpandedCP", "FlashShifter.SVE-FTM"], zh_files_found: ["[CP] Stardew Valley Expanded/i18n/zh.json"], nested_flattened: false, direct_cn_warning: false, target_dirs: sve.components.map((c) => c.rel_path), status: "ready", conflict_note: "保留 config.json；i18n/zh.json 将三路合并" }),
    mkStage({ filename: "SVE_zh_1.15.12.zip", source_path: `${dl}\\SVE_zh_1.15.12.zip`, size_bytes: 1_840_220, role: "overlay_translation", matched_suite_key: sve.suite_key, matched_suite_name: sve.display_name, target_category: sve.category, detected_version: "1.15.12-zh.1", manifests_found: [], zh_files_found: ["[CP] Stardew Valley Expanded/i18n/zh.json", "Stardew Valley Expanded Code/i18n/zh.json"], nested_flattened: false, direct_cn_warning: false, target_dirs: [sve.components[1].rel_path, sve.components[0].rel_path], status: "ready", conflict_note: null }),
    mkStage({ filename: "RSV_Chinese_2.5.17.zip", source_path: `${dl}\\RSV_Chinese_2.5.17.zip`, size_bytes: 3_120_880, role: "standalone_translation", matched_suite_key: rsv.suite_key, matched_suite_name: rsv.display_name, target_category: "[1]里村", detected_version: "2.5.17", manifests_found: ["Yuki.RSVChinese"], zh_files_found: [], nested_flattened: true, direct_cn_warning: false, target_dirs: ["[1]里村/[CP] RSV Chinese"], status: "ready", conflict_note: "已自动拆平嵌套目录 RSV_Chinese/RSV_Chinese/" }),
    mkStage({ filename: "Cornucopia - More Crops-19508-2-1-3.zip", source_path: `${dl}\\Cornucopia - More Crops-19508-2-1-3.zip`, size_bytes: 24_660_100, role: "new_mod", matched_suite_key: null, matched_suite_name: null, target_category: null, detected_version: "2.1.3", manifests_found: ["Cornucopia.MoreCrops", "Cornucopia.MoreCrops.CP"], zh_files_found: ["[CP] Cornucopia More Crops/i18n/zh.json"], nested_flattened: true, direct_cn_warning: false, target_dirs: [], status: "needs_review", conflict_note: "新 Mod：请选择目标中文分类目录" }),
    mkStage({ filename: "Seasonal Villager Outfits-5450-5-3-0.zip", source_path: `${dl}\\Seasonal Villager Outfits-5450-5-3-0.zip`, size_bytes: 131_008_020, role: "base_update", matched_suite_key: svo.suite_key, matched_suite_name: svo.display_name, target_category: svo.category, detected_version: "5.3.0", manifests_found: ["Poltergeister.SeasonalVillagerOutfits"], zh_files_found: [], nested_flattened: false, direct_cn_warning: true, target_dirs: [svo.components[0].rel_path], status: "needs_review", conflict_note: "当前安装为直改 content.json 汉化，覆盖后中文将丢失" }),
    collectionStage(st),
    portraitureStage(st),
  ];
  reorderStaging(st);
}

/** V1.5 P.4：没有 manifest 的散图包，按文件名和尺寸认成 Portraiture 立绘包，等玩家确认 */
function portraitureStage(st: State): StagingItem {
  const dl = st.settings.downloads_dir;
  const stress = Stress.stressEnabled();
  const portraiture = st.suites.find((s) => s.components.some((c) => c.unique_id === "Platonymous.Portraiture"));
  const rel = portraiture?.components.find((c) => c.unique_id === "Platonymous.Portraiture")?.rel_path ?? "Portraiture";
  const folder = stress ? `${Stress.NO_SPACE} 高清立绘` : "Seasonal HD Girls";
  const filename = stress ? `${Stress.NO_SPACE}-Portraiture-HD-29999-1-0.zip` : "Seasonal HD Girls - Portraiture-27777-1-2.zip";
  const folders: PortraitureSubFolderPlan[] = [
    {
      sub_id: "default", source_subdir: folder, target_folder: folder, selected: true, already_exists: false, valid_image_count: 14,
      matched_npcs: stress ? ["Abigail", "Haley", "Leah", "Emily", "Penny", "Maru", "Sophia", Stress.NO_SPACE] : ["Abigail", "Haley", "Leah", "Emily"], sample_tile_size: 256,
      planned_renames: [
        { from_rel_path: `${folder}/abigail.PNG`, to_filename: "Abigail.png", reason: "扩展名改成小写，角色名按游戏里的写法" },
        { from_rel_path: `${folder}/Haley_spring.png`, to_filename: "Haley_Spring.png", reason: "季节后缀按 Portraiture 的写法" },
      ],
      ignored_file_count: 2,
    },
  ];
  if (stress)
    folders.push({ sub_id: "option_b", source_subdir: `${folder} Option B`, target_folder: `${folder} Option B`, selected: false, already_exists: true, valid_image_count: 6, matched_npcs: ["Abigail", "Haley"], sample_tile_size: 64, planned_renames: [], ignored_file_count: 0 });
  return mkStage({
    filename, source_path: `${dl}\\${filename}`, size_bytes: 18_220_400, role: "portraiture_pack", matched_suite_key: null, matched_suite_name: null, target_category: null,
    detected_version: null, manifests_found: [], zh_files_found: [], nested_flattened: false, direct_cn_warning: false,
    target_dirs: folders.filter((f) => f.selected).map((f) => `${rel.replace(/^\./, "")}/Portraits/${f.target_folder}`), status: "needs_review", conflict_note: null,
    portraiture_pack: {
      confidence_score: 86,
      reasons: ["没有 manifest.json，也没有 content.json 和 .dll", "14 张图里有 12 张的文件名是角色名（阿比盖尔、海莉等）", "图片宽 512、高是单格的整数倍，像高清立绘", "压缩包名里写着 Portraiture"],
      warnings: stress ? [`${Stress.LONG_ZH}：${Stress.NO_SPACE}`] : [],
      portraiture_installed: !!portraiture, portraiture_enabled: !!portraiture && portraiture.enabled_state !== "disabled", portraiture_rel_path: rel.replace(/^\./, ""),
      confirmed: false, allow_without_portraiture: false, folders,
    },
  });
}

/** Wildflour / HxW 合集汉化包（N 网 28436）：一个压缩包里 29 个子目录，分别对应不同模组 */
const COLLECTION_DIRS = [
  "Atelier Goods", "Atelier Cauldron", "Lurking in the Dark", "Sophia", "Farmers Market Fisher Butcher Set", "Farmers Market Bakery Set",
  "Bakery Cafe Furniture", "Fairy Garden Indoor Furniture", "Boutique Bakery Furniture", "Seasonal Plants", "Fishing Shack", "Garden Gnomes",
  "Cottagecore Kitchen", "Witchy Furniture", "Apothecary Set", "Tea Shop", "Potion Shelves", "Moon Garden", "Herbal Remedies", "Magic Brooms",
  "Crystal Caves Decor", "Autumn Harvest Set", "Winter Lodge", "Spring Picnic", "Summer Beach Set", "Library Set", "Toy Shop", "Flower Shop", "Gift Wrap Set",
];
function collectionStage(st: State): StagingItem {
  const find = (n: string) => st.suites.find((s) => s.display_name.includes(n));
  const subs = COLLECTION_DIRS.map((dir, i): NonNullable<StagingItem["sub_targets"]>[number] => {
    const s = find(dir);
    const base = {
      sub_id: `sub_${String(i + 1).padStart(2, "0")}`, source_rel: `[CP] ${dir} (Chinese)/i18n/zh.json`, label: dir, kind: "overlay_zh",
      matched_suite_key: s?.suite_key ?? null, matched_suite_name: s?.display_name ?? null, target_rel_path: s?.components[0]?.rel_path ?? null,
      diff_summary: null as string | null, added_keys: 0, wording_diff_keys: 0, local_extra_keys: 0, note: null as string | null,
    };
    if (dir === "Atelier Cauldron" && s) return { ...base, match_status: "skipped_other_pairing", selected: false, note: "你已经装了独立的「[CP] Atelier Cauldron Chinese Translation Pack」，比合集里的更全" };
    if (dir === "Sophia" && s) return { ...base, match_status: "skipped_identical", selected: false, diff_summary: "和你本地的中文完全一样" };
    if (dir === "Fishing Shack" && !s)
      return {
        ...base, kind: "standalone_mod", source_rel: `[CP] ${dir} 中文/manifest.json`, matched_suite_key: "uid:mock.FishingShackZH", matched_suite_name: "[CP] Fishing Shack 中文",
        target_rel_path: "[1]汉化/[CP] Fishing Shack 中文", match_status: "skipped_older", selected: false, diff_summary: "独立汉化包 1.3.0 → 1.2.0", note: "你本地的版本更新（v1.3.0），合集里的是旧版（v1.2.0）",
      };
    if (dir === "Gift Wrap Set" && !s)
      return { ...base, kind: "standalone_mod", source_rel: `[CP] ${dir} 中文/manifest.json`, match_status: "new_standalone", selected: false, diff_summary: "新增独立汉化子模组 v1.0.0", note: "你本地没有这个汉化，也没法确认它对应的模组装没装，要装请自己勾选" };
    if (dir === "Lurking in the Dark" && s) return { ...base, match_status: "ambiguous", selected: false, note: "本地有两个文件夹都像是它，没法自动确定装到哪个" };
    if (s) return { ...base, match_status: "matched", selected: true, added_keys: 12 + (i % 5) * 7, wording_diff_keys: i % 3, diff_summary: `新增 ${12 + (i % 5) * 7} 条中文` };
    return { ...base, match_status: "skipped_not_installed", selected: false };
  });
  const linked = subs.map((x) => x.matched_suite_key).filter((k): k is string => !!k);
  const fname = "Wildflour HxW Chinese Translation Collection-28436-1-4-0.zip";
  return mkStage({
    filename: `9f2c4e1a7b3d5c6e8f0a1b2c3d4e5f60-${fname}`, source_path: `${DATA_DIR}\\staging\\nexus\\175890.zip`, size_bytes: 2_406_880,
    role: "overlay_translation", matched_suite_key: null, matched_suite_name: null, target_category: null, detected_version: "1.4.0",
    manifests_found: [], zh_files_found: subs.map((x) => x.source_rel), nested_flattened: true, direct_cn_warning: false,
    target_dirs: subs.filter((x) => x.selected && x.target_rel_path).map((x) => x.target_rel_path!), status: "needs_review",
    conflict_note: "合集汉化包：一个压缩包里有 29 个模组的汉化，请确认要装哪些", source_key: "nexus:28436:175890", linked_suite_keys: linked, sub_targets: subs,
  });
}

/** 装汉化时（保留本地中文）模拟出几条「新版措辞不同」 */
function mockWordingDiffs(state: State, s: ModSuite | undefined, rel: string): I18nWordingDiffItem[] {
  if (!s) return [];
  const out: I18nWordingDiffItem[] = [];
  for (const c of s.components) {
    const store = state.i18n.get(c.unique_id + "@" + i18nKeyPath(c));
    for (const e of store?.entries ?? []) {
      if (out.length >= 3) break;
      if (e.status !== "translated" || !e.zh_value) continue;
      out.push({
        suite_key: s.suite_key, suite_name: s.display_name, unique_id: c.unique_id, rel_path: rel || c.rel_path, file: "i18n/zh.json",
        key: e.key, en_value: e.en_value, kept_zh: e.zh_value, new_zh: e.zh_value.replace(/。$/, "").replace(/^/, "（新版）") + "。",
      });
    }
  }
  return out;
}

function mkStage(p: Omit<StagingItem, "stage_id" | "order_index">): StagingItem {
  return { stage_id: newId("stage"), order_index: 0, ...p };
}

function reorderStaging(st: State) {
  const order: Record<StagingRole, number> = {
    base_update: 1,
    standalone_translation: 2,
    overlay_translation: 3,
    mixed_bundle: 4,
    new_mod: 5,
    portraiture_pack: 6,
    unknown: 7,
  };
  st.staging.sort((a, b) => order[a.role] - order[b.role] || a.filename.localeCompare(b.filename));
  st.staging.forEach((s, i) => (s.order_index = i + 1));
}

// ─────────────────────────── derived refresh ───────────────────────────

function setCompEnabled(c: ModComponent, enabled: boolean) {
  if (c.enabled === enabled) return false;
  c.enabled = enabled;
  const base = c.folder_name.replace(/^\./, "");
  c.folder_name = enabled ? base : `.${base}`;
  const parts = c.rel_path.split("/");
  parts[parts.length - 1] = c.folder_name;
  c.rel_path = parts.join("/");
  return true;
}

function compIndex(st: State): Map<string, { comp: ModComponent; suite: ModSuite }> {
  const m = new Map<string, { comp: ModComponent; suite: ModSuite }>();
  for (const s of st.suites) for (const c of s.components) if (!m.has(c.unique_id) || c.enabled) m.set(c.unique_id, { comp: c, suite: s });
  return m;
}

function applyLogCounts(st: State, rep: SmapiLogReport) {
  const m = new Map<string, { e: number; w: number }>();
  for (const e of rep.errors) if (e.matched_suite_key) m.set(e.matched_suite_key, { e: (m.get(e.matched_suite_key)?.e ?? 0) + 1, w: m.get(e.matched_suite_key)?.w ?? 0 });
  for (const w of rep.warnings) if (w.matched_suite_key) m.set(w.matched_suite_key, { e: m.get(w.matched_suite_key)?.e ?? 0, w: (m.get(w.matched_suite_key)?.w ?? 0) + 1 });
  for (const s of st.suites) {
    s.smapi_log_error_count = m.get(s.suite_key)?.e ?? 0;
    s.smapi_log_warning_count = m.get(s.suite_key)?.w ?? 0;
  }
}

function refreshAll(st: State) {
  syncNestedPaths(st.suites);
  const idx = compIndex(st);
  for (const s of st.suites) {
    s.component_count = s.components.length;
    s.enabled_count = s.components.filter((c) => c.enabled).length;
    s.enabled_state = s.enabled_count === s.component_count ? "enabled" : s.enabled_count === 0 ? "disabled" : "partial";
    s.disk_bytes = s.components.reduce((n, c) => n + c.disk_bytes, 0);
    let missing = 0;
    for (const c of s.components) {
      for (const d of c.dependencies) {
        const hit = idx.get(d.unique_id);
        d.resolved_suite_key = hit?.suite.suite_key ?? null;
        if (!hit) d.status = "missing";
        else if (!hit.comp.enabled) d.status = "disabled";
        else if (d.minimum_version && cmpVer(hit.comp.installed_version, d.minimum_version) < 0) d.status = "outdated";
        else d.status = "ok";
        if (d.is_required && d.status !== "ok" && c.enabled) missing++;
      }
    }
    s.missing_dep_count = missing;
    s.translation_pairings = st.pairings.filter((p) => p.suite_key === s.suite_key);
    s.has_base_update = !!s.latest_version && cmpVer(s.latest_version, s.installed_version) > 0;
    s.dual_track_status = computeDual(s);
    s.compat = compatFor(s);
    s.smapi_status = s.compat.status;
    s.smapi_message = s.compat.summary;
    let miss = 0;
    let chg = 0;
    for (const c of s.components) {
      const store = st.i18n.get(c.unique_id + "@" + i18nKeyPath(c));
      if (!store) continue;
      for (const e of store.entries) {
        if (e.status === "missing") miss++;
        else if (e.status === "changed_en") chg++;
      }
    }
    s.missing_zh_keys = miss;
    s.changed_en_keys = chg;
  }
  for (const s of st.suites) s.has_local_avatar = st.customAvatars.has(s.suite_key) || st.cachedThumbs.has(s.suite_key);
  applyLogCounts(st, buildLogReport(st));
  for (const p of st.profiles) p.is_active = p.id === st.activeProfileId;
  for (const sv of st.saves) {
    sv.backup_count = st.backups.filter((b) => b.save_folder === sv.folder_name).length;
    sv.bound_profile_ids = st.profiles.filter((p) => p.bound_save_folder === sv.folder_name).map((p) => p.id);
    sv.bound_profile_names = st.profiles.filter((p) => p.bound_save_folder === sv.folder_name).map((p) => p.name);
  }
  for (const s of st.suites) {
    s.save_content = saveContentFor(s.display_name);
    s.adds_to_save = s.save_content.length > 0;
  }
  // 切到了存档绑定的方案 → 不一致提醒自动清除
  const m = st.v15.mismatch;
  if (m && st.activeProfileId && m.bound_profile_ids.includes(st.activeProfileId)) st.v15.mismatch = null;
}

/** i18n map 的 key 以组件初始 rel_path（启用态）为准，便于启停后仍可定位。 */
function i18nKeyPath(c: ModComponent): string {
  // V1.5：嵌套子组件的父目录也可能带 `.`（随父模组停用），全部去掉
  return c.rel_path
    .split("/")
    .map((x) => x.replace(/^\./, ""))
    .join("/");
}

function computeDual(s: ModSuite): DualTrackStatus {
  const p = s.translation_pairings;
  const hasTrUpd = (x: TranslationPairing) => {
    if (x.installed_file_id && x.installed_file_id === x.latest_file_id) return false;
    return !!(x.latest_version && x.installed_version && cmpVer(x.latest_version, x.installed_version) > 0);
  };
  const coversBase = (x: TranslationPairing) => !!(s.latest_version && x.latest_version && cmpVer(x.latest_version, s.latest_version) >= 0);
  const trUpdate = p.some(hasTrUpd);
  if (s.direct_cn_risk && s.has_base_update) return "direct_cn_warning";
  if (p.length > 0) {
    if (s.has_base_update && p.some((x) => hasTrUpd(x) && coversBase(x))) return "both_updatable_synced";
    if (s.has_base_update && p.some((x) => !hasTrUpd(x) && coversBase(x))) return "base_only_update";
    if (s.has_base_update) return "translation_lagging";
    if (trUpdate) return "translation_only_update";
    return "up_to_date";
  }
  if (s.has_base_update) return "base_only_update";
  if (!s.latest_version) return "untracked";
  return "up_to_date";
}

// ─────────────────────────── SMAPI log model ───────────────────────────

function buildLogReport(st: State, historical = false): SmapiLogReport {
  const find = (name: string) => st.suites.find((s) => s.display_name === name);
  const entry = (line: number, level: SmapiLogEntry["level"], source: string, message: string, suiteName: string | null, zh: string | null, minute: number): SmapiLogEntry => {
    const s = suiteName ? find(suiteName) : null;
    return {
      line_number: line,
      timestamp: iso(60 * 26 - minute),
      level,
      source,
      message,
      matched_suite_key: s?.suite_key ?? null,
      matched_suite_name: s?.display_name ?? null,
      zh_hint: zh,
    };
  };
  const errors: SmapiLogEntry[] = [
    entry(412, "error", "SMAPI", "Skipped mods: Dynamic Game Assets 物品包 because it requires mods which aren't installed (spacechase0.DynamicGameAssets).", "Dynamic Game Assets 物品包", "缺少前置 Dynamic Game Assets（已在 1.6 停更），建议卸载该物品包或寻找 CP 版替代。", 1),
    entry(418, "error", "SMAPI", "Skipped mods: Mister Ginger (Cat NPC) 汉化 because it requires mods which aren't installed (Hime.MisterGinger).", "Mister Ginger (Cat NPC) 汉化", "孤儿汉化：本体 Mister Ginger 未安装，汉化包无法加载。", 1),
    entry(431, "error", "SMAPI", "Failed loading mod 'Shop Tile Framework': its unique ID 'Cherry.ShopTileFramework' is used by multiple mods.", "Shop Tile Framework", "重复 UniqueID：同一 Mod 存在两个副本（含「- 副本」目录），请删除其一。", 2),
    entry(1877, "error", "Content Patcher", "Patch error: [CP] Stardew Valley Expanded > EditData Characters/Dialogue/Olivia failed: key 'dialogue.olivia.02' not found in i18n.", "Stardew Valley Expanded", "i18n 缺键：zh.json 缺少 dialogue.olivia.02，SVE 汉化补丁版本落后于本体。", 6),
    entry(2210, "error", "Alternative Textures", "Gwen's Medieval Buildings requires Alternative Textures 7.2.0 or later (installed 7.1.0).", "Gwen's Medieval Buildings", "前置版本过低：请先将 Alternative Textures 更新到 7.2.0+。", 7),
    entry(3105, "error", "Calcifer", "This mod requires SMAPI 4.6.0 or later. Please update SMAPI.", "Calcifer", "SMAPI 版本不足：当前 4.5.2，需要 4.6.0。", 8),
  ];
  const alerts: SmapiLogEntry[] = historical ? [] : [
    entry(3120, "alert", "SMAPI", "You can update 1 mod:", null, null, 9),
    entry(3121, "alert", "SMAPI", "Content Patcher: update available", "Content Patcher", null, 9),
  ];
  const warnings: SmapiLogEntry[] = [
    entry(220, "warn", "SMAPI", "Seasonal Villager Outfits has no update keys in its manifest... edited content.json contains non-ASCII text.", "Seasonal Villager Outfits", "检测到直改 content.json 汉化，更新本体将覆盖中文。", 0),
    entry(640, "warn", "SMAPI", "Lookup Anything: some translations are missing for 'zh' (37 keys).", "Lookup Anything", "汉化缺失 37 条，可在汉化工坊一键补翻。", 3),
    entry(712, "warn", "SMAPI", "Changed save serializer. It's no longer safe to remove SpaceCore.", "SpaceCore", "SpaceCore 修改了存档序列化，请勿在存档中途卸载。", 3),
    entry(801, "warn", "SMAPI", "Patched game code: Better Junimos patches Junimo.update which may conflict.", "Better Junimos", "Harmony 补丁可能与其他 Mod 冲突（正常提示）。", 3),
    entry(1290, "warn", "Content Patcher", "East Scarp: token 'LemurKat.EastScarpe.CP/ConfigToken' is deprecated.", "East Scarp", "已弃用 Token，等待作者更新，可忽略。", 5),
    entry(1302, "warn", "Content Patcher", "Sunberry Village: i18n 'zh' is missing 64 keys used by this version.", "Sunberry Village", "汉化缺 64 键，本体与汉化版本不同步。", 5),
    entry(1550, "warn", "SMAPI", "Juliet and Jessie the Joja Joke uses deprecated API (will break in SMAPI 5.0).", "Juliet and Jessie the Joja Joke", "使用了将被移除的旧 API，暂不影响游戏。", 6),
    entry(2650, "warn", "Farm Type Manager (FTM)", "Ridgeside Village (FTM): spawn area 'RSV_Forest' has invalid tile list.", "Ridgeside Village", "FTM 刷怪区域配置异常，通常无害。", 7),
  ];
  const skipped = [
    { name: "Dynamic Game Assets 物品包", reason: "requires mods which aren't installed (spacechase0.DynamicGameAssets)", zh: "缺少前置 DGA" },
    { name: "Mister Ginger (Cat NPC) 汉化", reason: "requires mods which aren't installed (Hime.MisterGinger)", zh: "本体缺失（孤儿汉化）" },
    { name: "Shop Tile Framework", reason: "its unique ID is used by multiple mods", zh: "重复 UniqueID" },
    { name: "Calcifer", reason: "requires SMAPI 4.6.0 or later", zh: "SMAPI 版本不足" },
  ].map((x) => {
    const s = find(x.name);
    return { name: x.name, reason: x.reason, matched_suite_key: s?.suite_key ?? null, zh_hint: x.zh };
  });
  const enabledSuites = st.suites.filter((s) => s.enabled_count > 0 && (s.last_load_ms ?? 0) > 0);
  const load_times_top = [...enabledSuites]
    .sort((a, b) => (b.last_load_ms ?? 0) - (a.last_load_ms ?? 0))
    .slice(0, 20)
    .map((s) => ({ mod_name: s.display_name, load_ms: s.last_load_ms ?? 0, matched_suite_key: s.suite_key, category: s.category }));
  const loaded = st.suites.reduce((n, s) => n + s.components.filter((c) => c.enabled).length, 0);
  const cpCount = st.suites.reduce((n, s) => n + s.components.filter((c) => c.enabled && c.dependencies.some((d) => d.is_content_pack_for)).length, 0);
  const total = st.suites.reduce((n, s) => n + (s.enabled_count > 0 ? s.last_load_ms ?? 0 : 0), 0);
  if (historical) {
    errors.splice(3);
    warnings.splice(5);
    skipped.splice(2);
  }
  return {
    log_path: historical ? `${LOG_DIR}\\SMAPI-latest.previous.txt` : `${LOG_DIR}\\SMAPI-latest.txt`,
    modified_at: historical ? iso(60 * 24 * 6) : iso(60 * 26 - 9),
    game_version: "1.6.15",
    smapi_version: SMAPI_VERSION,
    loaded_mod_count: historical ? loaded - 14 : loaded - cpCount,
    content_pack_count: historical ? cpCount - 8 : cpCount,
    total_load_ms: historical ? Math.round(total * 0.92) : total,
    error_count: errors.length,
    warn_count: warnings.length,
    alert_count: alerts.length,
    skipped_count: skipped.length,
    errors,
    warnings,
    alerts,
    skipped_mods: skipped,
    load_times_top,
    issues: mockLogIssues(find, historical),
  };
}

// ─────────────────────────── guards & jobs ───────────────────────────

let S: State | null = null;
function st(): State {
  if (!S) S = createState();
  return S;
}

function guardGame() {
  if (st().gameRunning)
    fail("GAME_RUNNING", "检测到星露谷物语或 SMAPI 正在运行，已阻止修改 Mods 目录。", { processes: ["StardewModdingAPI.exe"] });
}

function recordJob(j: Omit<JobRecord, "job_id" | "created_at" | "status" | "details_json"> & { details_json?: string | null; status?: JobRecord["status"] }, undo?: () => void): string {
  const job_id = newId("job");
  st().jobs.unshift({ job_id, created_at: iso(), status: j.status ?? "completed", details_json: j.details_json ?? null, ...j });
  if (undo) st().undo.set(job_id, { undo });
  return job_id;
}

const MOCK_BUILTIN_UID = "SdvModManager.NpcLook";
const MOCK_BUILTIN_KEY = `uid:${MOCK_BUILTIN_UID}`;

function findSuite(key: string): ModSuite {
  // 内置助手独立于演示库的数量统计，允许用保护页返回的键读取详情和配置。
  const look = st().npcLook;
  if (key === MOCK_BUILTIN_KEY && look.installed) {
    const suite = suiteFromSeed({
      name: "模组管家·换装与存档保护", cat: "未分类", author: "SdvModManager",
      ver: look.installedVersion ?? look.bundledVersion, tier: "normal", loc: "native_cn",
      comps: [{ id: MOCK_BUILTIN_UID, folder: MOCK_BUILTIN_UID, enabled: look.enabled, config: true }],
    }, key);
    suite.is_builtin = true;
    suite.enabled_count = Number(look.enabled);
    suite.enabled_state = look.enabled ? "enabled" : "disabled";
    suite.components[0].is_builtin = true;
    suite.components[0].rel_path = suite.components[0].folder_name;
    return suite;
  }
  const s = st().suites.find((x) => x.suite_key === key);
  if (!s) fail("NOT_FOUND", `未找到 Suite：${key}`);
  return s;
}

function allCategories(state: State): string[] {
  const set = new Set<string>(state.extraCategories);
  for (const s of state.suites) set.add(s.category);
  return [...set].sort((a, b) => a.localeCompare(b, "zh-CN"));
}

function hasIssues(s: ModSuite) {
  // V1.4：扫描阶段的直改中文候选只是“可能”，更新时还会逐文件核对，不算问题
  return s.missing_dep_count > 0 || s.smapi_log_error_count > 0 || s.smapi_log_warning_count > 0 || s.compat.is_problem;
}

function categoriesNodes(state: State): CategoryNode[] {
  return allCategories(state).map((name) => {
    const xs = state.suites.filter((s) => s.category === name);
    return {
      name,
      total: xs.length,
      enabled: xs.filter((s) => s.enabled_state === "enabled" && !s.parent_disabled).length,
      disabled: xs.filter(countsAsDisabled).length,
      updatable: xs.filter((s) => s.has_base_update).length,
      issues: xs.filter(hasIssues).length,
      disk_bytes: xs.reduce((n, s) => n + s.disk_bytes, 0),
    };
  });
}

function overview(): OverviewResponse {
  const state = st();
  const xs = state.suites;
  const graph = buildGraph(state);
  const logs = buildLogReport(state);
  const ap = state.profiles.find((p) => p.id === state.activeProfileId) ?? null;
  return {
    game_dir: state.settings.game_dir,
    mods_dir: state.settings.mods_dir,
    saves_dir: state.settings.saves_dir,
    smapi_log_path: `${LOG_DIR}\\SMAPI-latest.txt`,
    portable_data_dir: DATA_DIR,
    game_version: "1.6.15",
    smapi_installed_version: SMAPI_VERSION,
    smapi_latest_version: "4.5.3",
    smapi_update_url: "https://www.nexusmods.com/stardewvalley/mods/2400",
    smapi_update_available: true,
    last_scan_at: state.lastScanAt,
    last_scan_ms: state.lastScanMs,
    last_check_at: state.lastCheckAt,
    game_running: state.gameRunning,
    nxm_registered: state.nxmRegistered,
    nexus_account_mode: state.settings.nexus_account_mode,
    active_profile_id: ap?.id ?? null,
    active_profile_name: ap?.name ?? null,
    save_profile_mismatch: state.v15.mismatch ? clone(state.v15.mismatch) : null,
    stardrop_path_mismatch: {
      detected: true,
      stardrop_path: "D:\\steam\\steamapps\\common\\Stardew Valley\\Mods_Stardrop",
      active_path: MODS_DIR,
    },
    counts: {
      total_manifests: xs.reduce((n, s) => n + s.component_count, 0),
      total_suites: xs.length,
      // V1.5 F5-2：随父模组停用的套件计入停用数
      enabled_suites: xs.filter((s) => s.enabled_state === "enabled" && !s.parent_disabled).length,
      disabled_suites: xs.filter(countsAsDisabled).length,
      partial_suites: xs.filter((s) => s.enabled_state === "partial" && !s.parent_disabled).length,
      base_updatable: xs.filter((s) => !s.deferred_until_translation && s.has_base_update).length,
      both_updatable_synced: xs.filter((s) => !s.deferred_until_translation && s.dual_track_status === "both_updatable_synced").length,
      translation_lagging: xs.filter((s) => !s.deferred_until_translation && s.dual_track_status === "translation_lagging").length,
      translation_only_update: xs.filter((s) => !s.deferred_until_translation && s.dual_track_status === "translation_only_update").length,
      direct_cn_warning: xs.filter((s) => !s.deferred_until_translation && s.dual_track_status === "direct_cn_warning").length,
      github_auto_updatable: xs.filter((s) => !s.deferred_until_translation && s.has_base_update && s.auto_downloadable).length,
      paired_translations: state.pairings.length,
      overlay_unpaired: xs.filter((s) => s.localization_mode === "overlay_translation" && s.translation_pairings.length === 0).length,
      deferred_count: xs.filter((s) => s.deferred_until_translation).length,
      staged_archives: state.staging.filter((s) => s.status !== "installed").length,
      missing_deps_count: graph.issues.filter((i) => i.issue_type === "missing_required" || i.issue_type === "disabled_required").length,
      duplicate_ids_count: graph.issues.filter((i) => i.issue_type === "duplicate_unique_id").length,
      smapi_error_count: logs.error_count,
      smapi_warning_count: logs.warn_count,
      trash_count: state.trash.length,
      compat_broken_count: xs.filter((s) => s.compat.is_problem).length,
      compat_unofficial_count: xs.filter((s) => compatMatches(s.compat, "unofficial")).length,
      active_updatable: xs.filter((s) => !s.deferred_until_translation && (s.has_base_update || s.dual_track_status === "translation_only_update")).length,
      deferred_updatable: xs.filter((s) => s.deferred_until_translation && (s.has_base_update || s.dual_track_status === "translation_only_update")).length,
    },
    categories: categoriesNodes(state),
  };
}

// ─────────────────────────── dependency graph ───────────────────────────

function buildGraph(state: State): DependencyGraphResponse {
  const idx = compIndex(state);
  const nodes = new Map<string, DepGraphNode>();
  const edges: DepGraphEdge[] = [];
  const issues: DependencyIssue[] = [];
  const nexusUrl = (s: ModSuite) => (s.nexus_mod_id ? `https://www.nexusmods.com/stardewvalley/mods/${s.nexus_mod_id}` : null);
  for (const s of state.suites)
    for (const c of s.components) {
      if (nodes.has(c.unique_id)) continue;
      nodes.set(c.unique_id, {
        id: c.unique_id, suite_key: s.suite_key, display_name: c.name, category: s.category, enabled: c.enabled, installed: true,
        version: c.installed_version, priority_tier: s.priority_tier, nexus_url: nexusUrl(s), in_degree: 0, out_degree: 0,
      });
    }
  const KNOWN_MISSING: Record<string, string> = {
    "spacechase0.DynamicGameAssets": "https://www.nexusmods.com/stardewvalley/mods/9365",
    "Hime.MisterGinger": "https://www.nexusmods.com/stardewvalley/mods/18320",
    "Shockah.Kokoro": "https://www.nexusmods.com/stardewvalley/mods/18070",
  };
  for (const s of state.suites)
    for (const c of s.components)
      for (const d of c.dependencies) {
        if (!nodes.has(d.unique_id)) {
          nodes.set(d.unique_id, {
            id: d.unique_id, suite_key: null, display_name: d.unique_id, category: null, enabled: false, installed: false,
            version: null, priority_tier: null, nexus_url: KNOWN_MISSING[d.unique_id] ?? null, in_degree: 0, out_degree: 0,
          });
        }
        edges.push({ from_id: c.unique_id, to_id: d.unique_id, is_required: d.is_required, is_content_pack_for: d.is_content_pack_for, minimum_version: d.minimum_version, status: d.status });
        nodes.get(c.unique_id)!.out_degree++;
        nodes.get(d.unique_id)!.in_degree++;
        if (!c.enabled || !d.is_required) continue;
        const target = idx.get(d.unique_id);
        if (d.status === "missing") {
          const orphan = s.localization_mode === "standalone_translation_mod";
          issues.push({
            issue_type: orphan ? "orphan_translation" : "missing_required", severity: "error", suite_key: s.suite_key, unique_id: c.unique_id,
            mod_name: c.name, target_id: d.unique_id,
            message: orphan ? `汉化包「${c.name}」的本体 ${d.unique_id} 未安装` : `缺少必需前置 ${d.unique_id}`,
            suggested_url: KNOWN_MISSING[d.unique_id] ?? `https://www.nexusmods.com/stardewvalley/search/?gsearch=${encodeURIComponent(d.unique_id)}`,
          });
        } else if (d.status === "disabled") {
          issues.push({
            issue_type: "disabled_required", severity: "error", suite_key: s.suite_key, unique_id: c.unique_id, mod_name: c.name, target_id: d.unique_id,
            message: `必需前置「${target?.comp.name ?? d.unique_id}」已被禁用`, suggested_url: null,
          });
        } else if (d.status === "outdated") {
          issues.push({
            issue_type: "outdated_dep", severity: "warning", suite_key: s.suite_key, unique_id: c.unique_id, mod_name: c.name, target_id: d.unique_id,
            message: `需要 ${d.unique_id} ≥ ${d.minimum_version}，当前 ${target?.comp.installed_version}`,
            suggested_url: target ? nexusUrl(target.suite) : null,
          });
        }
      }
  const seen = new Map<string, { comp: ModComponent; suite: ModSuite }[]>();
  for (const s of state.suites) for (const c of s.components) seen.set(c.unique_id, [...(seen.get(c.unique_id) ?? []), { comp: c, suite: s }]);
  for (const [id, list] of seen)
    if (list.length > 1)
      issues.push({
        issue_type: "duplicate_unique_id", severity: "error", suite_key: list[1].suite.suite_key, unique_id: id, mod_name: list[0].comp.name, target_id: null,
        message: `UniqueID ${id} 出现 ${list.length} 次：${list.map((x) => x.comp.rel_path).join("、")}`, suggested_url: null,
      });
  for (const b of state.brokenManifests)
    issues.push({ issue_type: "broken_manifest", severity: "error", suite_key: null, unique_id: b.rel_path, mod_name: b.rel_path.split("/").pop() ?? b.rel_path, target_id: null, message: b.message, suggested_url: null });
  for (const s of state.suites)
    for (const c of s.components)
      if (c.minimum_api_version && cmpVer(c.minimum_api_version, SMAPI_VERSION) > 0)
        issues.push({
          issue_type: "unmet_minimum_api", severity: "warning", suite_key: s.suite_key, unique_id: c.unique_id, mod_name: c.name, target_id: null,
          message: `需要 SMAPI ${c.minimum_api_version}，当前 ${SMAPI_VERSION}`, suggested_url: "https://www.nexusmods.com/stardewvalley/mods/2400",
        });
  return { nodes: [...nodes.values()], edges, issues };
}

// ─────────────────────────── impact ───────────────────────────

function resolveTargets(state: State, target_type: "suite" | "component" | "category", targets: string[]): ModComponent[] {
  const out: ModComponent[] = [];
  for (const s of state.suites)
    for (const c of s.components) {
      if (target_type === "suite" && targets.includes(s.suite_key)) out.push(c);
      else if (target_type === "category" && targets.includes(s.category)) out.push(c);
      else if (target_type === "component" && (targets.includes(c.unique_id) || targets.includes(c.rel_path))) out.push(c);
    }
  return out;
}

function computeImpact(state: State, disabling: ModComponent[]): DependentSummary[] {
  const off = new Set(disabling.map((c) => c.unique_id));
  const enabledProviders = new Map<string, number>();
  for (const s of state.suites) for (const c of s.components) if (c.enabled) enabledProviders.set(c.unique_id, (enabledProviders.get(c.unique_id) ?? 0) + 1);
  const result: DependentSummary[] = [];
  const added = new Set<string>();
  let changed = true;
  while (changed) {
    changed = false;
    for (const s of state.suites)
      for (const c of s.components) {
        if (!c.enabled || off.has(c.unique_id) || added.has(c.unique_id)) continue;
        const via = c.dependencies.find((d) => d.is_required && off.has(d.unique_id));
        if (via) {
          added.add(c.unique_id);
          off.add(c.unique_id);
          changed = true;
          result.push({ suite_key: s.suite_key, display_name: c.name === s.display_name ? s.display_name : `${s.display_name} · ${c.name}`, unique_id: c.unique_id, category: s.category, enabled: true, via_dependency_id: via.unique_id });
        }
      }
  }
  return result;
}


// ─────────────────────────── M0.1：互斥组 / 封面 / config.json ───────────────────────────

function groupView(state: State, g: State["groups"][number]): ExclusiveGroup {
  const members = g.member_suite_keys.map((k) => state.suites.find((s) => s.suite_key === k)).filter((s): s is ModSuite => !!s);
  const on = members.filter((s) => s.enabled_state !== "disabled").map((s) => s.suite_key);
  return {
    ...g,
    member_suite_keys: members.map((m) => m.suite_key),
    active_suite_key: on.length === 1 ? on[0] : null,
    conflict_suite_keys: on.length > 1 ? on : [],
  };
}

function configStore(state: State, c: ModComponent) {
  let x = state.configs.get(c.unique_id);
  if (!x) {
    const base = c.unique_id === MOCK_BUILTIN_UID
      ? { data: { EnableSaveGuard: true }, labels: { EnableSaveGuard: ["读档时检查缺失模组与方案绑定", null] as [string, null] } }
      : configFor(c.unique_id);
    x = { ...base, backup: null };
    state.configs.set(c.unique_id, x);
  }
  return x;
}

function configFile(state: State, c: ModComponent): ModConfigFile {
  const config_path = `${MODS_DIR}\\${c.rel_path.replace(/\//g, "\\")}\\config.json`;
  if (!c.has_config)
    return { unique_id: c.unique_id, component_name: c.name, rel_path: c.rel_path, config_path, exists: false, has_backup: false, raw_json: "", fields: [] };
  const x = configStore(state, c);
  return {
    unique_id: c.unique_id, component_name: c.name, rel_path: c.rel_path, config_path, exists: true, has_backup: !!x.backup,
    raw_json: JSON.stringify(x.data, null, 2), fields: toFields(x.data, x.labels),
  };
}

function findComponent(state: State, uniqueId: string): ModComponent {
  if (uniqueId === MOCK_BUILTIN_UID) return findSuite(MOCK_BUILTIN_KEY).components[0];
  for (const s of state.suites) for (const c of s.components) if (c.unique_id === uniqueId) return c;
  fail("NOT_FOUND", `未找到组件 ${uniqueId}`);
}

function applySelection(state: State, groupId: string, selected: string | null, dryRun: boolean): ExclusiveSelectResult {
  const g = state.groups.find((x) => x.id === groupId);
  if (!g) fail("NOT_FOUND", "互斥组不存在");
  if (selected && !g.member_suite_keys.includes(selected)) fail("INVALID_INPUT", "所选 Mod 不在该互斥组内");
  if (!selected && !g.allow_none) fail("INVALID_INPUT", "该互斥组必须选择一个选项");
  const enabled: string[] = [];
  const disabled: string[] = [];
  const changed: { c: ModComponent; to: boolean }[] = [];
  for (const key of g.member_suite_keys) {
    const s = state.suites.find((x) => x.suite_key === key);
    if (!s) continue;
    const want = key === selected;
    const diff = s.components.filter((c) => c.enabled !== want);
    if (diff.length === 0) continue;
    (want ? enabled : disabled).push(key);
    for (const c of diff) changed.push({ c, to: want });
  }
  const risks = saveRisks(state.suites, changed.filter((x) => !x.to).map((x) => x.c), []);
  let job_id: string | null = null;
  if (!dryRun && changed.length) {
    changed.forEach(({ c, to }) => setCompEnabled(c, to));
    const selName = selected ? state.suites.find((x) => x.suite_key === selected)?.display_name : "原版默认（全部禁用）";
    job_id = recordJob(
      { job_type: "toggle", summary: `互斥组「${g.name}」单选：${selName}`, affected_count: changed.length, can_rollback: true, duration_ms: 20 + changed.length * 4 },
      () => changed.forEach(({ c, to }) => setCompEnabled(c, !to)),
    );
    refreshAll(state);
  }
  return { group_id: g.id, selected_suite_key: selected, job_id, enabled_suite_keys: enabled, disabled_suite_keys: disabled, save_content_risks: risks };
}

// ─────────────────────────── V1.1 · 素材预览 / 指南 / 快捷键 ───────────────────────────

const NPC_ORDER = Object.keys(NPC_LOOK);
const SEASONS = ["Spring", "Summer", "Fall", "Winter"];

function previewKind(s: ModSuite): SuitePreviewResponse["preview_kind"] {
  const deps = new Set(s.components.flatMap((c) => c.dependencies.map((d) => d.unique_id)));
  if (s.tags.includes("人物立绘") && s.priority_tier !== "framework") return "portrait";
  if (deps.has("PeacefulEnd.FashionSense") || s.tags.includes("穿搭")) return "fashion_sense";
  if (deps.has("PeacefulEnd.AlternativeTextures") || /buildings?/i.test(s.display_name)) return "building_at";
  if (s.tags.includes("UI 美化") || /interface/i.test(s.display_name)) return "ui_sprite";
  if (s.tags.some((t) => ["农场地图", "温室地图", "重色调", "农舍室内"].includes(t)) || /farm|greenhouse|recolou?r/i.test(s.display_name)) return "map_cover";
  return "mixed";
}

function portraitSubjects(s: ModSuite): string[] {
  // 每个立绘包缺少少量角色（确定性），用于演示「未包含」单元格
  return NPC_ORDER.filter((n, i) => i < 4 || hash(s.suite_key + n) % 6 !== 0);
}

function assetId(suiteKey: string, rel: string): string {
  return `ast_${hash(suiteKey + "|" + rel).toString(36)}${rel.length.toString(36)}`;
}

/** 生成某 Suite 的全部可预览 PNG 清单（模拟 Rust 端 walkdir + PNG IHDR 读取）。 */
function buildAssets(state: State, s: ModSuite): { kind: string; items: PreviewAssetItem[] } {
  const kind = previewKind(s);
  const items: PreviewAssetItem[] = [];
  const base = s.components[0]?.rel_path ?? s.display_name;
  const push = (rel: string, label: string, group: string, w: number, h: number, sheet: boolean, pixel: boolean, subject: string, variant: string) => {
    const id = assetId(s.suite_key, rel);
    state.assets.set(id, { suite_key: s.suite_key, kind, group, subject, variant, pixel });
    const bytes = Math.round((w * h * (pixel ? 0.35 : 1.6)) + (hash(rel) % 2400));
    items.push({ asset_id: id, rel_path: `${base}/${rel}`, label, group, width: w, height: h, is_portrait_sheet: sheet, is_pixel_art: pixel, size_bytes: bytes });
  };
  if (kind === "portrait") {
    const hd = /DSV|Diverse/i.test(s.display_name);
    const seasonal = /Seasonal|SCC/i.test(s.display_name);
    for (const n of portraitSubjects(s)) {
      if (seasonal) SEASONS.forEach((se) => push(`assets/Portraits/${n}_${se}.png`, `${n} · ${se}`, n, 128, 192, true, true, n, se));
      else push(`assets/Portraits/${n}.png`, n, n, hd ? 256 : 128, hd ? 384 : 192, true, !hd, n, "");
      if (seasonal || hash(s.suite_key + n) % 3 === 0) push(`assets/Portraits/${n}_Beach.png`, `${n} · 海滩`, n, hd ? 256 : 128, hd ? 384 : 192, true, !hd, n, "Beach");
    }
  } else if (kind === "building_at") {
    for (const b of ["Barn", "Coop", "Shed", "Silo", "Well", "Farmhouse"]) {
      SEASONS.forEach((se) => push(`Textures/${b}/texture_${se}.png`, `${b} · ${se}`, b, 112, 128, false, true, b, se));
    }
  } else if (kind === "fashion_sense") {
    const hairs = ["Bob", "Braids", "Bun", "Curly", "Long Wavy", "Pixie", "Ponytail", "Side Swept", "Twin Tails", "Messy", "Short Crop", "Wolf Cut"];
    hairs.forEach((n) => push(`Hairs/${n}/hair.png`, n, "Hairs", 96, 64, false, true, n, "Hairs"));
    ["Overalls", "Sweater", "Sundress", "Hoodie", "Kimono", "Flannel"].forEach((n) => push(`Shirts/${n}/shirt.png`, n, "Shirts", 96, 64, false, true, n, "Shirts"));
    ["Flower Clip", "Ribbon", "Star Pin", "Pearl Comb"].forEach((n) => push(`Accessories/${n}/accessory.png`, n, "Accessories", 96, 64, false, true, n, "Accessories"));
  } else if (kind === "ui_sprite") {
    [["LooseSprites/Cursors.png", "LooseSprites"], ["LooseSprites/Cursors2.png", "LooseSprites"], ["LooseSprites/textBox.png", "LooseSprites"], ["LooseSprites/DialogBoxGreen.png", "LooseSprites"], ["Maps/MenuTiles.png", "Maps"], ["Maps/MenuTilesUncolored.png", "Maps"], ["TileSheets/ChatBox.png", "TileSheets"], ["TileSheets/emotes.png", "TileSheets"]].forEach(([rel, g]) =>
      push(`assets/${rel}`, rel.split("/").pop()!.replace(".png", ""), g, 256, 144, false, true, rel, g),
    );
  } else if (kind === "map_cover") {
    push("preview.png", "地图预览", "Preview", 240, 180, false, false, "cover", "farm");
    ["spring", "summer", "fall", "winter"].forEach((se, i) => push(`assets/${se}_outdoorsTileSheet.png`, `${se} 外景图块`, "Tilesheets", 256, 144, false, true, se, String(i)));
    push("assets/paths.png", "路径图块", "Tilesheets", 64, 64, false, true, "paths", "");
  } else if (s.priority_tier !== "framework" || hash(s.suite_key) % 2 === 0) {
    const n = 1 + (hash(s.suite_key) % 3);
    for (let i = 0; i < n; i++) push(`assets/${["icon", "items", "buttons"][i]}.png`, ["icon", "items", "buttons"][i], "assets", 32, 32, false, true, String(i), "");
  }
  return { kind, items };
}

function assetDataUrl(spec: AssetSpec): string {
  switch (spec.kind) {
    case "portrait":
      return portraitSheetSvg(spec.suite_key, spec.subject, spec.pixel);
    case "building_at":
      return buildingSvg(spec.suite_key + spec.group, spec.variant);
    case "fashion_sense":
      return fashionSvg(spec.suite_key + spec.subject, spec.variant);
    case "ui_sprite":
      return uiSpriteSvg(spec.suite_key + spec.subject, spec.subject.split("/").pop() ?? spec.subject);
    case "map_cover":
      return spec.subject === "cover" ? farmMapSvg(spec.suite_key) : uiSpriteSvg(spec.suite_key + spec.subject, spec.subject);
    default:
      return iconSvg(spec.suite_key + spec.subject);
  }
}

function covers(state: State, s: ModSuite, kind: string): { cover_url: string | null; local_cover_data_url: string | null } {
  const local = kind === "map_cover" ? farmMapSvg(s.suite_key, s.display_name) : state.customAvatars.get(s.suite_key) ?? (state.cachedThumbs.has(s.suite_key) ? sceneSvg(s.suite_key) : null);
  return { cover_url: s.thumbnail_url, local_cover_data_url: local };
}

// ── 快捷键解析（模拟 Rust 端扫描 config.json 中的 SButton / KeybindList） ──

const SBUTTON_RE =
  /^(F([1-9]|1[0-9]|2[0-4])|[A-Z]|D[0-9]|NumPad[0-9]|(Left|Right)(Shift|Control|Alt|Windows|Trigger|Shoulder|Thumbstick)|Tab|Space|Enter|Escape|Back|Backspace|Delete|Insert|Home|End|PageUp|PageDown|Up|Down|Left|Right|Oem[A-Za-z0-9]+|Mouse(Left|Right|Middle|X1|X2)|Controller[A-Za-z]+|DPad[A-Za-z]+|Button[A-Z]|CapsLock)$/;
const HOTKEY_NAME_RE = /(key|toggle|bind|button|hotkey|summon|dismiss|menu)/i;
const MODIFIER_ORDER = ["leftcontrol", "rightcontrol", "leftshift", "rightshift", "leftalt", "rightalt"];

function parseBinding(v: string): string[][] | null {
  const alts = v.split(",").map((a) => a.split("+").map((t) => t.trim()).filter(Boolean)).filter((a) => a.length > 0);
  if (alts.length === 0) return null;
  return alts.every((a) => a.every((t) => SBUTTON_RE.test(t))) ? alts : null;
}

function normalizeBinding(alts: string[][]): { normalized: string; display: string } {
  const canon = alts
    .map((combo) => {
      const sorted = [...combo].sort((a, b) => {
        const ia = MODIFIER_ORDER.indexOf(a.toLowerCase());
        const ib = MODIFIER_ORDER.indexOf(b.toLowerCase());
        return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib) || a.localeCompare(b);
      });
      return sorted;
    })
    .sort((a, b) => a.join("+").localeCompare(b.join("+")));
  return {
    normalized: canon.map((c) => c.map((t) => t.toLowerCase()).join("+")).join(","),
    display: canon.map((c) => c.join(" + ")).join(", "),
  };
}

interface RawHotkey {
  suite: ModSuite;
  comp: ModComponent;
  config_key: string;
  binding: string;
  normalized: string;
  display: string;
  label_zh: string | null;
  unbound: boolean;
}

function scanHotkeys(state: State): RawHotkey[] {
  const out: RawHotkey[] = [];
  for (const s of state.suites) {
    for (const c of s.components) {
      if (!c.has_config) continue;
      const x = configStore(state, c);
      const visit = (obj: Record<string, unknown>, prefix: string, parentNamed: boolean) => {
        for (const [k, v] of Object.entries(obj)) {
          const path = prefix ? `${prefix}.${k}` : k;
          if (v && typeof v === "object" && !Array.isArray(v)) {
            if (!prefix) visit(v as Record<string, unknown>, path, /controls|keys|bindings/i.test(k));
            continue;
          }
          if (typeof v !== "string") continue;
          const named = parentNamed || HOTKEY_NAME_RE.test(k);
          const trimmed = v.trim();
          if (named && (trimmed === "" || /^none$/i.test(trimmed))) {
            out.push({ suite: s, comp: c, config_key: path, binding: trimmed || "None", normalized: "", display: "未绑定", label_zh: x.labels[path]?.[0] ?? null, unbound: true });
            continue;
          }
          const alts = parseBinding(trimmed);
          if (!alts || (!named && alts.some((a) => a.length === 1 && a[0].length === 1))) continue;
          const n = normalizeBinding(alts);
          out.push({ suite: s, comp: c, config_key: path, binding: trimmed, normalized: n.normalized, display: n.display, label_zh: x.labels[path]?.[0] ?? (prefix ? x.labels[prefix]?.[0] ?? null : null), unbound: false });
        }
      };
      visit(x.data, "", false);
    }
  }
  return out;
}

/** normalized_binding → 已启用且绑定该键的不同 Suite */
function enabledBindingOwners(raw: RawHotkey[]): Map<string, Map<string, string>> {
  const m = new Map<string, Map<string, string>>();
  for (const r of raw) {
    if (r.unbound || !r.comp.enabled) continue;
    const owners = m.get(r.normalized) ?? new Map<string, string>();
    owners.set(r.suite.suite_key, r.suite.display_name);
    m.set(r.normalized, owners);
  }
  return m;
}

// ─────────────────────────── V1.2 · 简介汉化 / 更新日志 ───────────────────────────

interface InstallChangelogRecord {
  suite_key: string;
  display_name: string;
  from_version: string;
  to_version: string;
  bullets: string[];
  summary_zh: string | null;
}

const CHANGELOG_ZH = new Map<string, string>([
  ...Object.values(CHANGELOG_SEEDS).flatMap((c) => c.entries.flatMap((e) => e.bullets)),
  ...CHANGELOG_POOL,
]);

const ENGINE_NAME: Record<string, string> = {
  openai_compatible: "OpenAI 兼容 API",
  ollama: "本地 Ollama",
  mymemory: "MyMemory 免费接口",
};

function resolveEngine(state: State, engine: string | undefined): string {
  const e = engine && engine !== "auto" ? engine : state.settings.has_llm_api_key ? "openai_compatible" : "mymemory";
  if (!(e in ENGINE_NAME)) fail("INVALID_INPUT", `未知翻译引擎：${e}`);
  if (e === "openai_compatible" && !state.settings.has_llm_api_key)
    fail("INVALID_INPUT", "尚未配置 OpenAI 兼容 API Key，请先在「便携设置 → 机翻引擎」中填写，或改用本地 Ollama / MyMemory");
  return e;
}

function engineUsedLabel(state: State, engine: string): string {
  if (engine === "openai_compatible") return `openai_compatible:${state.settings.llm_model}`;
  if (engine === "ollama") return `ollama:${state.settings.ollama_model}`;
  return engine;
}

function changelogSource(s: ModSuite): SuiteChangelogResponse["source"] {
  return s.nexus_mod_id ? "nexus_graphql" : s.github_repo ? "github_release" : null;
}

function changelogBlock(version: string, uploaded_at: string | null, bullets: string[]): ChangelogVersionBlock {
  return { version, uploaded_at, bullets, raw_text: bullets.map((b) => `- ${b}`).join("\n") };
}

function buildChangelog(s: ModSuite): ChangelogCache {
  const seed = CHANGELOG_SEEDS[s.display_name];
  if (seed) {
    const entries = seed.entries.map((e) => changelogBlock(e.version, iso(e.daysAgo * 1440), e.bullets.map((b) => b[0])));
    return { source: seed.source, entries, zh: seed.translated ? translateChangelogEntries(entries) : null, fetched_at: iso(35) };
  }
  const h = hash(s.suite_key);
  const source = changelogSource(s);
  // 部分作者从不填写更新说明 → 演示空状态
  if (!source || s.display_name === "Sunberry Village" || h % 5 === 0) return { source, entries: [], zh: null, fetched_at: iso() };
  const n = 2 + (h % 3);
  const bullets = [...new Set(Array.from({ length: n }, (_, i) => CHANGELOG_POOL[(h + i * 3) % CHANGELOG_POOL.length][0]))];
  return { source, entries: [changelogBlock(s.latest_version ?? s.installed_version, iso(1440 * (1 + (h % 20))), bullets)], zh: null, fetched_at: iso() };
}

/** 多版本时每段以「v版本」小标题开头，其余为「- 要点」行 */
function translateChangelogEntries(entries: ChangelogVersionBlock[]): string | null {
  if (entries.length === 0) return null;
  const multi = entries.length > 1;
  return entries
    .flatMap((e) => [...(multi ? [`v${e.version}`] : []), ...e.bullets.map((b) => `- ${CHANGELOG_ZH.get(b) ?? `【机翻】${b}`}`)])
    .join("\n");
}

function changelogResponse(s: ModSuite, c: ChangelogCache): SuiteChangelogResponse {
  return {
    suite_key: s.suite_key, display_name: s.display_name, installed_version: s.installed_version, latest_version: s.latest_version,
    source: c.source, entries: c.entries, summary_zh: c.zh, fetched_at: c.fetched_at,
  };
}

function changelogRecord(state: State, s: ModSuite, from: string, to: string): InstallChangelogRecord {
  const c = state.changelogs.get(s.suite_key) ?? buildChangelog(s);
  return { suite_key: s.suite_key, display_name: s.display_name, from_version: from, to_version: to, bullets: c.entries.flatMap((e) => e.bullets), summary_zh: c.zh };
}

function englishNexusSummary(s: ModSuite): string {
  const what: Record<string, string> = {
    "[1]前置": "A framework that other mods build on",
    "[1]美化": "Retextures parts of the game with a fresh, cohesive art style",
    "[1]功能性": "Quality-of-life tweaks that make everyday farm life smoother",
    "[2]农场地图": "A custom map replacement for your farm or farm buildings",
    "[2]NPC扩充": "Adds new villagers with their own dialogue, events and heart scenes",
    "[3]家具装饰": "A set of cohesive new furniture and decorations sold in shops",
  };
  return `${s.display_name} by ${s.author}. ${what[s.category] ?? "Adds new content to Stardew Valley"}. Current version ${s.latest_version ?? s.installed_version}, compatible with Stardew Valley 1.6 and SMAPI 4.x.`;
}

function genericDescription(s: ModSuite): string {
  if (s.localization_mode === "native_cn") return mockNativeCnSummary(s.display_name, s.category);
  const what: Record<string, string> = {
    "[1]前置": "A framework mod that other mods depend on.",
    "[1]美化": "Retextures parts of the game with a fresh, cohesive art style.",
    "[1]功能性": "Adds quality-of-life features to make everyday farm life smoother.",
    "[2]农场地图": "A custom map replacement for your farm or farm buildings.",
  };
  return `${s.display_name} by ${s.author}. ${what[s.category] ?? "Adds new content to Stardew Valley."}`;
}

function beginnerTips(s: ModSuite, hotkeys: RawHotkey[]): string[] {
  const seed = GUIDE_SEEDS[s.primary_unique_id];
  const tips: string[] = [...(seed?.tips ?? [])];
  const deps = new Set(s.components.flatMap((c) => c.dependencies.map((d) => d.unique_id)));
  const kind = previewKind(s);
  if (s.priority_tier === "framework") tips.push("前置框架：本身几乎没有可见内容，为其他 Mod 提供支持，请勿随意禁用");
  if (deps.has("PeacefulEnd.AlternativeTextures")) tips.push("AT 贴图包：在罗宾木匠店买「油漆桶」，手持点击对应建筑 / 家具即可切换外观");
  if (deps.has("PeacefulEnd.FashionSense")) tips.push("FS 穿搭包：用「手镜 Hand Mirror」在游戏内打开换装菜单选择");
  if (kind === "portrait") tips.push("立绘包：放进 Mods 后自动替换对话头像；多套立绘包请用互斥组单选一套");
  if (s.tags.includes("农场地图")) tips.push("农场地图：需在新建存档时选择对应农场类型，已有存档切换地图会导致建筑错位");
  if (s.components.some((c) => c.dependencies.some((d) => d.is_content_pack_for && d.unique_id === "Pathoschild.ContentPatcher")) && !deps.has("PeacefulEnd.AlternativeTextures") && kind !== "portrait")
    tips.push("CP 内容包：放进 Mods 文件夹即自动生效，无需额外操作");
  // 定制提示已讲过按键时不再重复生成
  if (!seed?.tips?.length) for (const h of hotkeys.filter((x) => !x.unbound).slice(0, 2)) tips.push(`游戏内按 ${h.display} ${h.label_zh ? `→ ${h.label_zh}` : `（${h.config_key}）`}`);
  if (s.components.some((c) => c.has_config)) tips.push("可在「模组配置」页签里可视化修改 config.json，保存前自动备份");
  if (s.localization_mode === "untranslated") tips.push("暂无中文：可到「双轨汉化」页签自动搜索中文汉化包");
  return [...new Set(tips)].slice(0, 6);
}

// ─────────────────────────── V1.1.1 · N 网在线检索 & 本体 + 汉化联动安装 ───────────────────────────

/** 解析 N 网尾号：3753 / Nexus:3753 / https://www.nexusmods.com/stardewvalley/mods/3753?tab=files */
function parseNexusId(q: string): string | null {
  const t = q.trim();
  const m = /^(?:nexus:)?\s*(\d{1,7})$/i.exec(t) ?? /nexusmods\.com\/stardewvalley\/mods\/(\d+)/i.exec(t);
  return m ? m[1] : null;
}

const NEXUS_BASE = "https://www.nexusmods.com/stardewvalley/mods";

function nexusItem(state: State, c: NexusCatalogSeed): NexusSearchResultItem {
  const local = state.suites.find((x) => x.nexus_mod_id === c.id && x.components.length > 0);
  return {
    mod_id: c.id, name: c.name, summary: c.summary, version: c.ver, author: c.author, endorsements: c.endorse, downloads: c.downloads,
    updated_at: iso(60 * 24 * c.days), thumbnail_url: c.noThumb ? null : sceneSvg(`nexus:${c.id}`), picture_url: c.noThumb ? null : sceneSvg(`nexus:${c.id}`, c.name),
    url: `${NEXUS_BASE}/${c.id}`, installed_suite_key: local?.suite_key ?? null, installed_version: local?.installed_version ?? null,
  };
}

/** 未收录在目录里的已安装 Mod 也能按尾号查到（模拟 GraphQL v2 按 ID 查询） */
function catalogFor(state: State, id: string): NexusCatalogSeed | null {
  const c = NEXUS_CATALOG.find((x) => x.id === id);
  if (c) return c;
  const s = state.suites.find((x) => x.nexus_mod_id === id);
  if (!s) return null;
  const h = hash(id);
  return {
    id, name: s.display_name, author: s.author, ver: s.latest_version ?? s.installed_version, zh: "", summary: genericDescription(s),
    endorse: 200 + (h % 40000), downloads: 5000 + (h % 900000), days: h % 200, mainFileId: 100000 + (h % 30000), mainKb: Math.max(20, Math.round(s.disk_bytes / 1024 / 3)),
  };
}

function directFileUrl(modId: string, fileId: number): string {
  return `${NEXUS_BASE}/${modId}?tab=files&file_id=${fileId}&nmm=1`;
}

function bundleFiles(c: NexusCatalogSeed): NexusFileOption[] {
  const main: NexusFileOption = {
    file_id: c.mainFileId, name: `${c.name} ${c.ver}`, version: c.ver, category: "MAIN", size_kb: c.mainKb,
    uploaded_at: iso(60 * 24 * c.days), direct_file_url: directFileUrl(c.id, c.mainFileId), is_recommended: true,
  };
  const extra = (c.extraFiles ?? []).map((f, i) => ({
    file_id: c.mainFileId - 17 - i * 31, name: f.name, version: f.ver, category: f.cat, size_kb: f.kb,
    uploaded_at: iso(60 * 24 * (c.days + 20 + i * 40)), direct_file_url: directFileUrl(c.id, c.mainFileId - 17 - i * 31), is_recommended: false,
  }));
  return [main, ...extra];
}

function bundleTranslations(c: NexusCatalogSeed): NexusTranslationOption[] {
  return (c.trans ?? [])
    .map((t) => ({
      mod_id: t.id, name: t.name, version: t.ver, author: t.author, summary: t.summary, endorsements: t.endorse, updated_at: iso(60 * 24 * t.days),
      url: `${NEXUS_BASE}/${t.id}`, match_reason: t.reason, confidence: t.conf, recommended_file_id: t.fileId, recommended_file_name: t.fileName,
      direct_file_url: directFileUrl(t.id, t.fileId),
    }))
    .sort((a, b) => b.confidence - a.confidence);
}

// ─────────────────────────── command handlers ───────────────────────────

type Handler = (payload: never) => unknown | Promise<unknown>;

const handlers: Record<string, Handler> = {
  // A
  get_health: (): HealthStatus => {
    const state = st();
    const ap = state.profiles.find((p) => p.id === state.activeProfileId) ?? null;
    return {
      status: "ok", version: state.appUpdate.currentVersion, platform: "windows (browser-mock)", portable_data_dir: DATA_DIR, game_running: state.gameRunning,
      active_profile_id: ap?.id ?? null, active_profile_name: ap?.name ?? null,
    };
  },
  get_overview: () => stressCounts(overview()),
  scan_mods: async (p: ScanRequest): Promise<ScanResponse> => {
    const job = newId("scan");
    const total = st().suites.reduce((n, s) => n + s.component_count, 0);
    const t0 = performance.now();
    for (let i = 1; i <= 5; i++) {
      await sleep(70);
      emit("scan_progress", Math.round((total * i) / 5), total, i < 5 ? ["jwalk 并发遍历 Mods/ …", "零拷贝解析 manifest.json …", "构建 Suite 分组与依赖图 …", "识别五类汉化与双轨状态 …"][i - 1] : "扫描完成", job);
    }
    if (p.check_remote || p.check_smapi) {
      emit("scan_progress", total, total, "并发查询 SMAPI v3.0 / Nexus / GitHub 更新 …", job);
      await sleep(260);
      st().lastCheckAt = iso();
    }
    const ms = Math.round(280 + (performance.now() - t0) / 8 + Math.random() * 90);
    st().lastScanMs = ms;
    st().lastScanAt = iso();
    refreshAll(st());
    return { job_id: job, scan_ms: ms, overview: stressCounts(overview()) };
  },
  detect_game_paths: async (): Promise<DetectedPaths> => {
    await sleep(240);
    return {
      game_dir: GAME_DIR, mods_dir: MODS_DIR, saves_dir: SAVES_DIR, smapi_log_dir: LOG_DIR, seven_zip_path: "C:\\Program Files\\7-Zip\\7z.exe",
      game_version: "1.6.15", smapi_version: SMAPI_VERSION,
      stardrop_path_mismatch: { detected: true, stardrop_path: `${GAME_DIR}\\Mods_Stardrop`, active_path: MODS_DIR },
    };
  },

  // B
  list_suites: (q: SuiteQuery): SuiteListResponse => {
    const state = st();
    let xs = state.suites;
    const s = q.search?.trim().toLowerCase();
    // N 网尾号：纯数字 / Nexus:3753 / 完整 Nexus 链接 → 精确匹配 nexus_mod_id
    const nexusId = s ? parseNexusId(s) : null;
    if (s)
      xs = xs.filter(
        (x) =>
          (nexusId !== null && x.nexus_mod_id === nexusId) ||
          (state.notes.get(x.suite_key) ?? GUIDE_SEEDS[x.primary_unique_id]?.note ?? "").toLowerCase().includes(s) ||
          x.display_name.toLowerCase().includes(s) ||
          (x.summary_zh ?? "").toLowerCase().includes(s) ||
          x.author.toLowerCase().includes(s) ||
          x.category.toLowerCase().includes(s) ||
          x.tags.some((t) => t.toLowerCase().includes(s)) ||
          x.components.some((c) => c.unique_id.toLowerCase().includes(s) || c.rel_path.toLowerCase().includes(s) || c.name.toLowerCase().includes(s)),
      );
    if (q.category) xs = xs.filter((x) => x.category === q.category);
    if (q.enabled_filter && q.enabled_filter !== "all") xs = xs.filter((x) => x.enabled_state === q.enabled_filter);
    if (q.dual_track_status) xs = xs.filter((x) => x.dual_track_status === q.dual_track_status);
    if (q.localization_mode) xs = xs.filter((x) => x.localization_mode === q.localization_mode);
    if (q.priority_tier) xs = xs.filter((x) => x.priority_tier === q.priority_tier);
    if (q.tag) xs = xs.filter((x) => x.tags.includes(q.tag!));
    if (q.has_issues_only) xs = xs.filter(hasIssues);
    if (q.adds_to_save_only) xs = xs.filter((x) => !!x.adds_to_save);
    if (q.compat_status) xs = xs.filter((x) => compatMatches(x.compat, q.compat_status));
    if (q.updatable_only) xs = xs.filter((x) => x.has_base_update || x.dual_track_status === "translation_only_update");
    if (q.has_pairing !== null && q.has_pairing !== undefined) xs = xs.filter((x) => (x.translation_pairings.length > 0) === q.has_pairing);
    const tierOrder = { framework: 0, expansion: 1, normal: 2, cosmetic: 3 };
    const stateOrder = { partial: 0, enabled: 1, disabled: 2 };
    const sorted = [...xs];
    switch (q.sort ?? "name") {
      case "priority":
        sorted.sort((a, b) => tierOrder[a.priority_tier] - tierOrder[b.priority_tier] || a.display_name.localeCompare(b.display_name));
        break;
      case "status":
        sorted.sort((a, b) => stateOrder[a.enabled_state] - stateOrder[b.enabled_state] || a.display_name.localeCompare(b.display_name));
        break;
      case "category":
        sorted.sort((a, b) => a.category.localeCompare(b.category, "zh-CN") || a.display_name.localeCompare(b.display_name));
        break;
      case "size":
        sorted.sort((a, b) => b.disk_bytes - a.disk_bytes);
        break;
      case "load_time":
        sorted.sort((a, b) => (b.last_load_ms ?? 0) - (a.last_load_ms ?? 0));
        break;
      default:
        sorted.sort((a, b) => a.display_name.localeCompare(b.display_name, "zh-CN"));
    }
    return { items: clone(sorted), total: sorted.length };
  },
  get_suite_detail: (p: SuiteKeyPayload): ModSuiteDetail => {
    const state = st();
    const s = findSuite(p.suite_key);
    const ids = new Set(s.components.map((c) => c.unique_id));
    const dependents: DependentSummary[] = [];
    for (const o of state.suites) {
      if (o.suite_key === s.suite_key) continue;
      for (const c of o.components) {
        const via = c.dependencies.find((d) => ids.has(d.unique_id));
        if (via) dependents.push({ suite_key: o.suite_key, display_name: c.name, unique_id: c.unique_id, category: o.category, enabled: c.enabled, via_dependency_id: via.unique_id });
      }
    }
    const rep = buildLogReport(state);
    const smapi_log_entries = [...rep.errors, ...rep.warnings, ...rep.alerts].filter((e) => e.matched_suite_key === s.suite_key);
    return { suite: clone(s), dependents, smapi_log_entries };
  },
  preview_disable_impact: (p: DisableImpactRequest): DisableImpactResponse => {
    const state = st();
    const comps = resolveTargets(state, p.target_type, p.targets);
    const affected = computeImpact(state, comps);
    return {
      target_component_count: comps.length,
      affected_dependents: affected,
      save_content_risks: saveRisks(state.suites, comps, affected),
      ...boundSaveOf(state.profiles, state.activeProfileId, state.saves),
    };
  },
  toggle_mods: async (p: ToggleModsRequest): Promise<ToggleModsResult> => {
    const state = st();
    if (!p.dry_run) guardGame();
    const comps = resolveTargets(state, p.target_type, p.targets);
    // V1.6 Q 节演示联调：支持直接通过 suggested_action 停用/恢复演示态的 SinZational Speedy Solutions（不改既有演示套件总数）
    if (comps.length === 0 && p.target_type === "suite" && p.targets.length === 1 && p.targets[0] === "nexus:37301") {
      const changed = mockV16Boot.sinzEnabled !== p.enable;
      const renamed = changed
        ? [{
            from: p.enable ? "[1]功能性/.SinZational Speedy Solutions" : "[1]功能性/SinZational Speedy Solutions",
            to: p.enable ? "[1]功能性/SinZational Speedy Solutions" : "[1]功能性/.SinZational Speedy Solutions",
          }]
        : [];
      let job_id: string | null = null;
      if (!p.dry_run && changed) {
        const prev = mockV16Boot.sinzEnabled;
        mockV16Boot.sinzEnabled = p.enable;
        job_id = recordJob(
          {
            job_type: "toggle",
            summary: `${p.enable ? "启用" : "禁用"} 1 个组件：SinZational Speedy Solutions`,
            affected_count: 1,
            can_rollback: true,
            duration_ms: 16,
            details_json: JSON.stringify({ renamed }),
          },
          () => {
            mockV16Boot.sinzEnabled = prev;
          },
        );
      }
      return {
        job_id,
        changed_count: changed ? 1 : 0,
        skipped_count: changed ? 0 : 1,
        affected_dependents: [],
        renamed_paths: renamed,
        npc_look_cleaned_choices: [],
        save_content_risks: [],
        parent_disabled_warning: null,
      };
    }
    if (comps.length === 0) fail("NOT_FOUND", "未找到要切换的目标 Mod");
    const affected = p.enable ? [] : computeImpact(state, comps);
    // V1.5 F1：停用前的存档内容风险（下游会连带失效，不管选不选一起停用都算）
    const risks = p.enable ? [] : saveRisks(state.suites, comps, affected);
    const all = [...comps];
    if (!p.enable && p.cascade_dependents) {
      const ids = new Set(affected.map((a) => a.unique_id));
      for (const s of state.suites) for (const c of s.components) if (ids.has(c.unique_id)) all.push(c);
    }
    const renamed: { from: string; to: string }[] = [];
    let skipped = 0;
    const changedComps: ModComponent[] = [];
    for (const c of all) {
      if (c.enabled === p.enable) {
        skipped++;
        continue;
      }
      const from = c.rel_path;
      if (!p.dry_run) {
        setCompEnabled(c, p.enable);
        changedComps.push(c);
      }
      const parts = from.split("/");
      const base = parts[parts.length - 1].replace(/^\./, "");
      parts[parts.length - 1] = p.enable ? base : `.${base}`;
      renamed.push({ from, to: parts.join("/") });
    }
    let job_id: string | null = null;
    if (!p.dry_run && changedComps.length > 0) {
      await sleep(60);
      const names = [...new Set(changedComps.map((c) => c.name))];
      job_id = recordJob(
        {
          job_type: "toggle",
          summary: `${p.enable ? "启用" : "禁用"} ${changedComps.length} 个组件：${names.slice(0, 3).join("、")}${names.length > 3 ? ` 等` : ""}${p.cascade_dependents && affected.length ? `（含下游 ${affected.length} 个）` : ""}`,
          affected_count: changedComps.length,
          can_rollback: true,
          duration_ms: 18 + changedComps.length * 3,
          details_json: JSON.stringify({ renamed_paths: renamed.slice(0, 50) }),
        },
        () => {
          changedComps.forEach((c) => setCompEnabled(c, !p.enable));
          syncLooks(state);
        },
      );
      refreshAll(state);
    }
    const cleaned = !p.dry_run && changedComps.length > 0 ? syncLooks(state) : [];
    // V1.5 F5-2：单独启用随父模组停用的子模组，而外层父模组这次没有一起启用 → 提醒
    const hidden = p.enable ? comps.find((c) => c.parent_disabled && !comps.some((x) => x !== c && c.rel_path.startsWith(x.rel_path + "/"))) : undefined;
    const parentName = hidden ? (hidden.disabled_parent_name ?? "外层文件夹") : null;
    return {
      job_id, changed_count: p.dry_run ? renamed.length : changedComps.length, skipped_count: skipped, affected_dependents: affected, renamed_paths: renamed, npc_look_cleaned_choices: cleaned,
      save_content_risks: risks,
      parent_disabled_warning: parentName ? `父模组「${parentName}」停用中，单独启用它也不会被游戏加载。` : null,
    };
  },
  list_all_tags: (): TagCount[] => {
    const m = new Map<string, number>();
    for (const s of st().suites) for (const t of s.tags) m.set(t, (m.get(t) ?? 0) + 1);
    return [...m.entries()].map(([tag, count]) => ({ tag, count })).sort((a, b) => b.count - a.count);
  },
  set_suite_tags: (p: SetTagsRequest): string[] => {
    const s = findSuite(p.suite_key);
    s.tags = [...new Set(p.tags.map((t) => t.trim()).filter(Boolean))];
    return [...s.tags];
  },
  create_category_folder: (p: CreateCategoryRequest): CategoryNode => {
    guardGame();
    const name = p.name.trim();
    if (!name || /[\\/:*?"<>|]/.test(name) || name.startsWith(".")) fail("INVALID_INPUT", "分类名不能为空，且不能包含 \\ / : * ? \" < > | 或以 . 开头");
    if (allCategories(st()).includes(name)) fail("INVALID_INPUT", `分类「${name}」已存在`);
    st().extraCategories.add(name);
    return { name, total: 0, enabled: 0, disabled: 0, updatable: 0, issues: 0, disk_bytes: 0 };
  },
  move_suite_category: async (p: MoveCategoryRequest): Promise<ModSuite> => {
    guardGame();
    const s = findSuite(p.suite_key);
    if (!allCategories(st()).includes(p.target_category)) fail("NOT_FOUND", `目标分类不存在：${p.target_category}`);
    const prev = s.category;
    if (prev === p.target_category) return clone(s);
    const apply = (from: string, to: string) => {
      s.category = to;
      for (const c of s.components) {
        c.category = to;
        c.rel_path = to + c.rel_path.slice(from.length);
        const old = c.unique_id + "@" + i18nKeyPath({ ...c, rel_path: from + c.rel_path.slice(to.length) });
        const store = st().i18n.get(old);
        if (store) {
          st().i18n.delete(old);
          st().i18n.set(c.unique_id + "@" + i18nKeyPath(c), store);
        }
      }
    };
    apply(prev, p.target_category);
    await sleep(80);
    recordJob({ job_type: "move_category", summary: `移动「${s.display_name}」：${prev} → ${p.target_category}`, affected_count: s.component_count, can_rollback: true, duration_ms: 24 }, () => apply(p.target_category, prev));
    refreshAll(st());
    return clone(s);
  },
  uninstall_suites: async (p: UninstallRequest): Promise<JobReport> => {
    if (!p.dry_run) guardGame();
    const state = st();
    const targets = p.suite_keys.map(findSuite);
    const ids = new Set(targets.flatMap((s) => s.components.map((c) => c.unique_id)));
    const orphans = state.suites.filter(
      (s) => !p.suite_keys.includes(s.suite_key) && s.localization_mode === "standalone_translation_mod" && s.components.some((c) => c.dependencies.some((d) => ids.has(d.unique_id))),
    );
    // V1.5 F1：卸载预览只算风险与孤儿汉化包，不动任何文件
    const targetComps = targets.flatMap((s) => s.components);
    const risks = saveRisks(state.suites, targetComps, computeImpact(state, targetComps));
    if (p.dry_run) {
      await sleep(40);
      // 与后端 ops.rs 一致：status = "dry_run"
      return { job_id: "", status: "dry_run", affected_count: targets.length, message: `预览卸载 ${targets.length} 个模组`, orphan_translations: clone(orphans), dry_run: true, save_content_risks: risks };
    }
    const removeList = p.include_orphan_translations ? [...targets, ...orphans] : targets;
    const job_id = newId("job");
    const trashIds: string[] = [];
    for (const s of removeList) {
      const trash_id = newId("trash");
      trashIds.push(trash_id);
      state.trash.unshift({
        trash_id, job_id, suite_key: s.suite_key, display_name: s.display_name, original_category: s.category,
        original_paths: s.components.map((c) => `${MODS_DIR}\\${c.rel_path.replace(/\//g, "\\")}`), size_bytes: s.disk_bytes, deleted_at: iso(),
      });
      state.trashSuites.set(trash_id, [s]);
    }
    state.suites = state.suites.filter((s) => !removeList.includes(s));
    await sleep(120);
    state.jobs.unshift({
      job_id, job_type: "uninstall", summary: `软卸载 ${removeList.length} 个 Suite：${removeList.slice(0, 3).map((s) => s.display_name).join("、")}${removeList.length > 3 ? " 等" : ""}`,
      affected_count: removeList.reduce((n, s) => n + s.component_count, 0), status: "completed", can_rollback: true, duration_ms: 160, created_at: iso(), details_json: null,
    });
    state.undo.set(job_id, {
      undo: () => {
        for (const tid of trashIds) {
          const xs = state.trashSuites.get(tid);
          if (xs) state.suites.push(...xs);
          state.trashSuites.delete(tid);
        }
        state.trash = state.trash.filter((t) => !trashIds.includes(t.trash_id));
      },
    });
    refreshAll(state);
    return {
      job_id, status: "completed", affected_count: removeList.length,
      message: `已移入回收站 ./data/trash/${job_id}/，可随时原样还原`,
      orphan_translations: p.include_orphan_translations ? [] : clone(orphans),
      dry_run: false,
      save_content_risks: risks,
    };
  },
  list_trash: (): TrashEntry[] => clone(st().trash),
  restore_trash: async (p: TrashIdPayload): Promise<JobReport> => {
    guardGame();
    const state = st();
    const t = state.trash.find((x) => x.trash_id === p.trash_id);
    if (!t) fail("NOT_FOUND", "回收站记录不存在");
    const xs = state.trashSuites.get(t.trash_id) ?? [];
    for (const s of xs) if (state.suites.some((o) => o.suite_key === s.suite_key)) fail("INVALID_INPUT", `「${s.display_name}」已存在于 Mods 中，无法还原（请先卸载新版本）`);
    state.suites.push(...xs);
    state.trashSuites.delete(t.trash_id);
    state.trash = state.trash.filter((x) => x.trash_id !== t.trash_id);
    await sleep(90);
    const job_id = recordJob({ job_type: "restore_trash", summary: `从回收站还原「${t.display_name}」→ ${t.original_category}`, affected_count: xs.length, can_rollback: false, duration_ms: 90 });
    refreshAll(state);
    return { job_id, status: "completed", affected_count: xs.length, message: `已原样还原至 ${t.original_category}` };
  },
  purge_trash: (p: TrashIdPayload): SimpleOk => {
    const state = st();
    const t = state.trash.find((x) => x.trash_id === p.trash_id);
    if (!t) fail("NOT_FOUND", "回收站记录不存在");
    state.trash = state.trash.filter((x) => x.trash_id !== p.trash_id);
    state.trashSuites.delete(p.trash_id);
    return { ok: true, message: `已永久清除，释放 ${(t.size_bytes / 1048576).toFixed(1)} MB` };
  },
  open_path_in_explorer: (p: PathPayload): SimpleOk => {
    if (!p.path) fail("INVALID_INPUT", "路径为空");
    return { ok: true, message: `浏览器预览模式：已模拟在资源管理器中打开 ${p.path}` };
  },

  // C
  get_dependency_graph: (): DependencyGraphResponse => buildGraph(st()),
  list_smapi_logs: (): SmapiLogFileSummary[] => [
    { filename: "SMAPI-latest.txt", path: `${LOG_DIR}\\SMAPI-latest.txt`, modified_at: iso(60 * 26 - 9), size_bytes: 1_284_330, is_latest: true },
    { filename: "SMAPI-crash.txt", path: `${LOG_DIR}\\SMAPI-crash.txt`, modified_at: iso(60 * 24 * 3), size_bytes: 1_402_118, is_latest: false },
    { filename: "SMAPI-latest.previous.txt", path: `${LOG_DIR}\\SMAPI-latest.previous.txt`, modified_at: iso(60 * 24 * 6), size_bytes: 1_198_007, is_latest: false },
  ],
  parse_smapi_log: async (p: SmapiLogRequest): Promise<SmapiLogReport> => {
    await sleep(120);
    const historical = !!p.log_path && !p.log_path.endsWith("SMAPI-latest.txt");
    const rep = buildLogReport(st(), historical);
    if (!historical) applyLogCounts(st(), rep);
    if (p.log_path) rep.log_path = p.log_path;
    return rep;
  },

  // D
  list_profiles: (): ModProfile[] => clone(st().profiles),
  create_profile: (p: CreateProfileRequest): ModProfile => {
    const state = st();
    if (!p.name.trim()) fail("INVALID_INPUT", "预设名称不能为空");
    const id = newId("profile");
    let snapshot: Record<string, boolean>;
    if (p.clone_from_profile_id) {
      const src = state.profileStates.get(p.clone_from_profile_id);
      if (!src) fail("NOT_FOUND", "要克隆的预设不存在");
      snapshot = { ...src };
    } else {
      snapshot = {};
      for (const s of state.suites) for (const c of s.components) snapshot[c.unique_id] = c.enabled;
    }
    state.profileStates.set(id, snapshot);
    const v = Object.values(snapshot);
    const prof: ModProfile = {
      id, name: p.name.trim(), description: p.description, color: p.color || "#7a4f8c", bound_save_folder: p.bound_save_folder ?? null,
      enabled_count: v.filter(Boolean).length, disabled_count: v.filter((x) => !x).length, is_active: false, created_at: iso(), updated_at: iso(),
    };
    state.profiles.push(prof);
    refreshAll(state);
    return clone(prof);
  },
  update_profile: (p: UpdateProfileRequest): ModProfile => {
    const state = st();
    const prof = state.profiles.find((x) => x.id === p.profile_id);
    if (!prof) fail("NOT_FOUND", "预设不存在");
    if (p.name !== undefined && p.name !== null) {
      if (!p.name.trim()) fail("INVALID_INPUT", "预设名称不能为空");
      prof.name = p.name.trim();
    }
    if (p.description !== undefined && p.description !== null) prof.description = p.description;
    if (p.color) prof.color = p.color;
    if (p.bound_save_folder !== undefined) prof.bound_save_folder = p.bound_save_folder || null;
    if (p.recapture_current_state) {
      const snap: Record<string, boolean> = {};
      for (const s of state.suites) for (const c of s.components) snap[c.unique_id] = c.enabled;
      state.profileStates.set(prof.id, snap);
      const v = Object.values(snap);
      prof.enabled_count = v.filter(Boolean).length;
      prof.disabled_count = v.filter((x) => !x).length;
    }
    prof.updated_at = iso();
    refreshAll(state);
    return clone(prof);
  },
  delete_profile: (p: ProfileIdPayload): SimpleOk => {
    const state = st();
    const prof = state.profiles.find((x) => x.id === p.profile_id);
    if (!prof) fail("NOT_FOUND", "预设不存在");
    if (prof.is_active) fail("INVALID_INPUT", "不能删除当前激活的预设，请先切换到其他预设");
    state.profiles = state.profiles.filter((x) => x.id !== p.profile_id);
    state.profileStates.delete(p.profile_id);
    refreshAll(state);
    return { ok: true, message: `已删除预设「${prof.name}」（未删除任何 Mod 文件）` };
  },
  switch_profile: async (p: SwitchProfileRequest): Promise<ProfileSwitchReport> => {
    const state = st();
    const prof = state.profiles.find((x) => x.id === p.profile_id);
    if (!prof) fail("NOT_FOUND", "预设不存在");
    if (!p.dry_run) guardGame();
    const snap = state.profileStates.get(prof.id) ?? {};
    const toEnable: ModComponent[] = [];
    const toDisable: ModComponent[] = [];
    let unchanged = 0;
    const known = new Set<string>();
    for (const s of state.suites)
      for (const c of s.components) {
        const key = c.unique_id;
        known.add(key);
        const want = snap[key];
        if (want === undefined || want === c.enabled) unchanged++;
        else if (want) toEnable.push(c);
        else toDisable.push(c);
      }
    const missing = Object.keys(snap).filter((k) => !known.has(k) && snap[k]);
    // V1.5 F1：切换前计算（风险要按切换前的启用状态算）
    const risks = saveRisks(state.suites, toDisable, []);
    const bound = boundSaveOf(state.profiles, state.activeProfileId, state.saves);
    let job_id: string | null = null;
    if (!p.dry_run) {
      const total = toEnable.length + toDisable.length;
      job_id = newId("job");
      emit("profile_switched", 0, total, `正在切换至「${prof.name}」…`, job_id);
      await sleep(180);
      toEnable.forEach((c) => setCompEnabled(c, true));
      toDisable.forEach((c) => setCompEnabled(c, false));
      emit("profile_switched", Math.round(total * 0.6), total, "原地重命名 . 前缀 …", job_id);
      await sleep(160);
      const prevActive = state.activeProfileId;
      state.activeProfileId = prof.id;
      state.jobs.unshift({
        job_id, job_type: "switch_profile", summary: `切换预设「${prof.name}」：+${toEnable.length} 启用 / -${toDisable.length} 禁用`, affected_count: total,
        status: "completed", can_rollback: true, duration_ms: 340, created_at: iso(), details_json: null,
      });
      state.undo.set(job_id, {
        undo: () => {
          toEnable.forEach((c) => setCompEnabled(c, false));
          toDisable.forEach((c) => setCompEnabled(c, true));
          state.activeProfileId = prevActive;
        },
      });
      refreshAll(state);
      emit("profile_switched", total, total, `已切换至「${prof.name}」`, job_id, { profile_id: prof.id });
    }
    return {
      profile_id: prof.id, profile_name: prof.name, job_id, enabled_count: toEnable.length, disabled_count: toDisable.length,
      unchanged_count: unchanged, missing_components: missing,
      save_content_risks: risks, ...bound,
    };
  },
  list_saves: (): SaveGameInfo[] => clone(st().saves),
  backup_save: async (p: BackupSaveRequest): Promise<SaveBackupRecord> => {
    const state = st();
    const sv = state.saves.find((s) => s.folder_name === p.save_folder);
    if (!sv) fail("NOT_FOUND", "存档不存在");
    await sleep(260);
    const rec: SaveBackupRecord = {
      backup_id: newId("bk"), save_folder: sv.folder_name, farm_name: sv.farm_name, label: p.label?.trim() || "手动备份",
      archive_path: `${DATA_DIR}\\save_backups\\${sv.folder_name}\\${Date.now()}.zip`, size_bytes: Math.round(sv.size_bytes * 0.23), created_at: iso(),
    };
    state.backups.unshift(rec);
    refreshAll(state);
    return rec;
  },
  list_save_backups: (p: OptionalSaveFolderPayload): SaveBackupRecord[] =>
    clone(st().backups.filter((b) => !p.save_folder || b.save_folder === p.save_folder).sort((a, b) => b.created_at.localeCompare(a.created_at))),
  restore_save_backup: async (p: SaveBackupIdPayload): Promise<SimpleOk> => {
    const state = st();
    if (state.gameRunning) fail("GAME_RUNNING", "检测到星露谷物语正在运行，已阻止还原存档。");
    const b = state.backups.find((x) => x.backup_id === p.backup_id);
    if (!b) fail("NOT_FOUND", "备份不存在");
    await sleep(300);
    const sv = state.saves.find((s) => s.folder_name === b.save_folder);
    state.backups.unshift({ ...b, backup_id: newId("bk"), label: "还原前自动备份", created_at: iso() });
    if (sv) sv.last_played_at = b.created_at;
    refreshAll(state);
    return { ok: true, message: `已还原「${b.farm_name}」至 ${b.label}，还原前已自动备份当前存档` };
  },
  launch_game: async (p: LaunchGameRequest): Promise<LaunchGameResult> => {
    const state = st();
    if (state.gameRunning) fail("GAME_RUNNING", "游戏已在运行中");
    // V1.5 F2：游戏或 SMAPI 的文件指纹变了 → 先不启动，把检查结果交给前端（每次变化只拦一次）
    if (state.v15.versionChange && !p.acknowledge_version_change && !mockBisectActive()) {
      return { launched: false, pid: null, backup_created: null, backups_created: [], warning: null, version_change: clone(state.v15.versionChange) };
    }
    state.v15.versionChange = null;
    const backupsAll: SaveBackupRecord[] = [];
    if (p.backup_all_saves) {
      for (const sv of state.saves) backupsAll.push((await handlers.backup_save({ save_folder: sv.folder_name, label: "版本变化后启动前备份" } as never)) as SaveBackupRecord);
    }
    let backup: SaveBackupRecord | null = null;
    const active = state.profiles.find((x) => x.id === state.activeProfileId);
    const saveFolder = p.save_folder_override ?? active?.bound_save_folder ?? null;
    // V1.5 F3：这次「读的是哪个存档」——指定了就是它，否则是方案绑定的存档，再否则是最近玩的那个
    const loadedSave =
      state.v15.nextLoadedSave ?? saveFolder ?? [...state.saves].sort((a, b) => b.last_played_at.localeCompare(a.last_played_at))[0]?.folder_name ?? null;
    state.v15.nextLoadedSave = null;
    const playedProfile = active ?? null;
    // 闪退排查期间开始时已备份全部存档，不再每轮备份
    if (p.backup_bound_save && saveFolder && !mockBisectActive()) {
      backup = (await handlers.backup_save({ save_folder: saveFolder, label: p.save_folder_override ? "按存档启动前自动备份" : "启动前自动备份" } as never)) as SaveBackupRecord;
    }
    state.gameRunning = true;
    const pid = 10000 + Math.floor(Math.random() * 50000);
    emit("game_status_changed", 1, 1, "StardewModdingAPI.exe 已启动", null, { running: true, pid });
    const total = state.suites.reduce((n, s) => n + s.enabled_count, 0);
    const launchedAt = iso();
    // 二分排查中：Mock 设定的「元凶」开着就闪退，关着就正常退出（缩短等待，方便预览）
    const culprit = mockCulpritEnabled(bisectHost);
    const forcedCrash = typeof localStorage !== "undefined" && localStorage.getItem("sdv.mock.crash") === "1";
    const crash = culprit ?? forcedCrash;
    // e2e：localStorage["sdv.mock.quickExit"]="1" 时游戏 1 秒后正常退出（验证退出后首页复位、存档-方案不一致等）
    const quickExit = typeof localStorage !== "undefined" && localStorage.getItem("sdv.mock.quickExit") === "1";
    const quick = mockBisectActive() || forcedCrash || quickExit;
    void (async () => {
      const stages: Array<{ sub_phase: string; sub_phase_zh: string; elapsed_ms: number }> = [
        { sub_phase: "mod_metadata_scan", sub_phase_zh: "正在扫描模组清单与依赖顺序...", elapsed_ms: 3500 },
        { sub_phase: "dll_load_and_entry", sub_phase_zh: `正在初始化 ${total} 个模组...`, elapsed_ms: 20200 },
        { sub_phase: "game_launched_event", sub_phase_zh: "正在执行框架启动钩子（FS / AT 等）...", elapsed_ms: 28000 },
        { sub_phase: "cp_first_tick_parse", sub_phase_zh: "内容补丁正在解析 273 个内容包...", elapsed_ms: 43000 },
        { sub_phase: "locale_switch_propagation", sub_phase_zh: "正在切换中文界面与合成大贴图...", elapsed_ms: 68000 },
        { sub_phase: "title_ready", sub_phase_zh: "游戏已到标题画面", elapsed_ms: 78800 },
      ];
      const steps = stages.length;
      for (let i = 1; i <= steps; i++) {
        await sleep(quick ? 200 : 650);
        const stg = stages[i - 1];
        const isReady = i === steps;
        emit(
          "smapi_launch_update",
          Math.round((total * i) / steps),
          total,
          isReady ? "游戏已到标题画面：6 个红字报错，8 个黄字警告" : stg.sub_phase_zh,
          null,
          {
            phase: isReady ? "ready" : "loading",
            errors: 6,
            warnings: 8,
            load_ms: isReady ? stg.elapsed_ms : i >= 2 ? 20200 : null,
            sub_phase: stg.sub_phase,
            sub_phase_zh: stg.sub_phase_zh,
            elapsed_ms: stg.elapsed_ms,
            mods_ready_ms: i >= 2 ? 20200 : null,
            title_ready_ms: isReady ? stg.elapsed_ms : null,
            boot_run_id: isReady ? mockV16Boot.runs[0]?.run_id ?? null : null,
          },
        );
      }
      await sleep(quick ? 900 : 22000);
      state.gameRunning = false;
      const runSecs = quick ? 94 : 1260;
      lastExit = crash
        ? {
            exit_id: newId("exit"), kind: "crash", title_zh: "游戏闪退了",
            reasons: ["SMAPI 写了这次的崩溃记录（SMAPI-crash.txt）", "退出码 1", `这次运行了 1 分 34 秒`],
            exit_code: 1, exit_code_text: "1", run_secs: runSecs, launched_at: launchedAt, exited_at: iso(), crash_log_found: true, mods_loaded: true,
            excerpt: [
              "[20:03:40 ERROR SMAPI] An error occurred in the overridden update loop: NullReferenceException: Object reference not set to an instance of an object.",
              "[20:03:41 CRITICAL SMAPI] The game crashed when updating, and SMAPI was unable to recover the game.",
            ],
            log_snapshot: "exit_logs/mock.txt",
          }
        : {
            exit_id: newId("exit"), kind: "normal", title_zh: "游戏正常退出", reasons: ["游戏按正常流程关闭", "退出码 0", quick ? "这次运行了 1 分 34 秒" : "这次运行了 21 分 0 秒"],
            exit_code: 0, exit_code_text: "0", run_secs: runSecs, launched_at: launchedAt, exited_at: iso(), crash_log_found: false, mods_loaded: true, excerpt: [], log_snapshot: null,
          };
      if (forcedCrash) localStorage.removeItem("sdv.mock.crash");
      // V1.5 F3：读过的存档绑定了别的方案 → 记一条不一致提醒
      const sv = loadedSave ? state.saves.find((x) => x.folder_name === loadedSave) : undefined;
      if (sv) {
        sv.last_played_at = iso();
        const notice = buildMismatch(sv, playedProfile, state.profiles);
        if (notice) state.v15.mismatch = notice;
      }
      lastExit.loaded_save_folders = sv ? [sv.folder_name] : [];
      lastExit.save_profile_mismatch = state.v15.mismatch ? clone(state.v15.mismatch) : null;
      emit("game_status_changed", 0, 0, lastExit.title_zh, null, { running: false, game_running: false, exit: lastExit });
      // V1.5 F5-1：退出时进度归零（current 0 / total 0）
      emit("smapi_launch_update", 0, 0, "游戏已退出，SMAPI-latest.txt 已更新", null, { phase: "exited" });
      // V1.6 R：退出事件先发，save-guard 增量同步排在后面，做完再推 save_guard_updated
      await sleep(300);
      emit("save_guard_updated", state.saves.length, state.saves.length, "游戏退出后已同步进存档保护清单", null, null);
    })();
    return {
      launched: true, pid, backup_created: backup, backups_created: backupsAll,
      warning: saveFolder ? null : "当前预设未绑定存档，已跳过启动前自动备份",
      version_change: null,
    };
  },

  // E
  set_suite_defer: (p: DeferSuiteRequest): ModSuite => {
    const s = findSuite(p.suite_key);
    s.deferred_until_translation = p.deferred;
    return clone(s);
  },
  get_update_queue: (): UpdateQueueResponse => {
    const state = st();
    const dlState = (key: string | null, installedAlready: boolean): QueueDownloadStatus => {
      if (key && state.queueDownloadStates.get(key) === "downloading") return "downloading";
      if (key) {
        const hit = state.staging.find((x) => x.source_key === key);
        if (hit) return hit.status === "installed" ? "installed" : "ready";
      }
      if (installedAlready) return "installed";
      if (key && state.queueDownloadStates.get(key) === "waiting_browser") return "waiting_browser";
      return "idle";
    };
    const items: QueueItem[] = state.suites
      .filter((s) => s.has_base_update || s.dual_track_status === "translation_only_update" || s.compat.has_unofficial_update)
      .map((s) => {
        const unofficialOnly = !s.has_base_update && s.dual_track_status !== "translation_only_update";
        const baseFileId = s.base_direct_file_url ? Number(/file_id=(\d+)/.exec(s.base_direct_file_url)?.[1] ?? 0) || null : null;
        const baseKey = s.nexus_mod_id && baseFileId ? `nexus:${s.nexus_mod_id}:${baseFileId}` : s.nexus_mod_id ? `nexus:${s.nexus_mod_id}:manual` : null;
        const baseStatus: QueueDownloadStatus = s.has_base_update ? dlState(baseKey, false) : "installed";
        const links = s.translation_pairings.map((tp) => {
          const hasUpd = !(tp.installed_file_id && tp.installed_file_id === tp.latest_file_id) && !!(tp.latest_version && tp.latest_version !== tp.installed_version);
          const manual = hasUpd && tp.source_type === "nexus" && !tp.latest_file_id;
          const trKey = tp.source_type === "nexus" ? (tp.latest_file_id ? `nexus:${tp.source_id}:${tp.latest_file_id}` : `nexus:${tp.source_id}:manual`) : `${tp.source_type}:${tp.source_id}:manual`;
          return {
            pairing_id: tp.id, name: tp.translation_name, source_type: tp.source_type, source_id: tp.source_id, installed_version: tp.installed_version,
            latest_version: tp.latest_version, file_id: tp.latest_file_id, url: tp.translation_url,
            direct_file_url: tp.latest_file_id && tp.source_type === "nexus" ? `${tp.translation_url}?tab=files&file_id=${tp.latest_file_id}` : null,
            changelog_note: hasUpd ? CHANGELOG_NOTES[tp.translation_name] ?? null : null,
            installed_file_id: tp.installed_file_id ?? null,
            has_update: hasUpd,
            needs_manual_file_selection: manual,
            manual_selection_reason: manual ? "N 网未找到可自动下载的主文件或更新文件，请手动打开页面选择文件" : null,
            download_status: dlState(trKey, !hasUpd),
          };
        });
        const parts: QueueDownloadStatus[] = [];
        if (s.has_base_update) parts.push(baseStatus);
        for (const l of links) if (l.has_update) parts.push(l.download_status);
        const rowStatus: QueueDownloadStatus = parts.includes("downloading")
          ? "downloading"
          : parts.includes("waiting_browser")
            ? "waiting_browser"
            : parts.length > 0 && parts.every((x) => x === "installed")
              ? "installed"
              : parts.includes("ready")
                ? "ready"
                : "idle";
        return {
          suite_key: s.suite_key, display_name: s.display_name, category: s.category, priority_tier: s.priority_tier,
          installed_version: s.installed_version, latest_version: unofficialOnly ? s.compat.unofficial_version : s.latest_version, dual_track_status: s.dual_track_status,
          direct_cn_risk: s.direct_cn_risk, deferred_until_translation: s.deferred_until_translation,
          update_kind: unofficialOnly ? ("unofficial" as const) : ("official" as const),
          unofficial_url: s.compat.unofficial_url, unofficial_version: s.compat.unofficial_version,
          auto_download_via: !s.has_base_update || unofficialOnly ? null : s.auto_downloadable ? "github" : s.nexus_mod_id ? (state.settings.nexus_account_mode === "premium" ? "nexus_premium" : "nxm_manual") : null,
          nexus_mod_id: s.nexus_mod_id,
          base_file_id: baseFileId,
          base_url: unofficialOnly ? s.compat.unofficial_url : s.base_url, base_direct_file_url: unofficialOnly ? null : s.base_direct_file_url,
          translation_links: links,
          changelog_entries: state.changelogs.get(s.suite_key)?.entries ?? [],
          changelog_zh: state.changelogs.get(s.suite_key)?.zh ?? null,
          changelog_source: state.changelogs.get(s.suite_key)?.source ?? null,
          download_status: rowStatus,
          base_download_status: baseStatus,
        };
      });
    const tiers = ["framework", "expansion", "normal", "cosmetic"] as const;
    const groups: QueueGroup[] = tiers.map((t) => ({ priority_tier: t, items: items.filter((i) => i.priority_tier === t) })).filter((g) => g.items.length > 0);
    const deferred_total = items.filter((i) => i.deferred_until_translation).length;
    const active_total = items.filter((i) => !i.deferred_until_translation && i.update_kind !== "unofficial").length;
    return { items: groups.flatMap((g) => g.items), total: items.length, active_total, deferred_total, groups };
  },
  list_pairings: (): TranslationPairing[] => clone(st().pairings),
  discover_pairings: async (p: SuiteKeyPayload): Promise<DiscoverPairingsResponse> => {
    const s = findSuite(p.suite_key);
    emit("discover_progress", 0, 3, `为「${s.display_name}」检索 Nexus 中文汉化候选…`);
    await sleep(380);
    emit("discover_progress", 3, 3, "检索完成");
    return { suite_key: s.suite_key, candidates: candidatesFor(s) };
  },
  discover_pairings_batch: async (p: BatchDiscoverRequest): Promise<BatchDiscoverResponse> => {
    const state = st();
    let xs = p.suite_keys?.length ? p.suite_keys.map(findSuite) : state.suites;
    if (p.only_unpaired_overlay) xs = xs.filter((s) => s.localization_mode === "overlay_translation" && s.translation_pairings.length === 0);
    xs = xs.slice(0, Math.max(1, p.limit));
    const job = newId("discover");
    const items = [];
    for (let i = 0; i < xs.length; i++) {
      if (i % 4 === 0) {
        emit("discover_progress", i, xs.length, `检索「${xs[i].display_name}」中文汉化…`, job);
        await sleep(90);
      }
      const c = candidatesFor(xs[i]);
      items.push({ suite_key: xs[i].suite_key, display_name: xs[i].display_name, top_candidate: c[0] ?? null, candidates_count: c.length });
    }
    emit("discover_progress", xs.length, xs.length, `批量发现完成：${items.filter((i) => i.top_candidate).length} 个命中`, job);
    return { job_id: job, processed: xs.length, discovered: items.filter((i) => i.top_candidate).length, items };
  },
  save_pairing: async (p: SavePairingRequest): Promise<TranslationPairing> => {
    const state = st();
    findSuite(p.suite_key);
    if (!p.translation_name.trim() || !p.source_id.trim()) fail("INVALID_INPUT", "汉化名称与来源 ID 不能为空");
    await sleep(180);
    const existing = state.pairings.find((x) => x.suite_key === p.suite_key && x.source_type === p.source_type && x.source_id === p.source_id);
    const h = hash(p.source_id);
    const base: Omit<TranslationPairing, "id"> = {
      suite_key: p.suite_key, translation_kind: p.translation_kind, source_type: p.source_type, source_id: p.source_id,
      translation_unique_id: p.translation_unique_id ?? null, translation_name: p.translation_name, translation_url: p.translation_url,
      installed_version: p.installed_version ?? null, latest_version: p.installed_version ?? `1.${h % 9}.${h % 5}`, latest_file_id: 100000 + (h % 30000),
      latest_file_name: null, updated_at: iso(60 * 24 * (h % 60)), endorsements: h % 900, verified_by_user: true, notes: p.notes ?? "",
    };
    let result: TranslationPairing;
    if (existing) {
      Object.assign(existing, base);
      result = existing;
    } else {
      result = { id: state.nextPairingId++, ...base };
      state.pairings.push(result);
    }
    refreshAll(state);
    return clone(result);
  },
  delete_pairing: (p: PairingIdPayload): SimpleOk => {
    const state = st();
    if (!state.pairings.some((x) => x.id === p.pairing_id)) fail("NOT_FOUND", "配对不存在");
    state.pairings = state.pairings.filter((x) => x.id !== p.pairing_id);
    refreshAll(state);
    return { ok: true };
  },
  export_pairings: (): string =>
    JSON.stringify({ format: "sdv-mod-manager/pairings@1", exported_at: iso(), pairings: st().pairings.map(({ id: _id, ...rest }) => rest) }, null, 2),
  import_pairings: (p: ImportPairingsRequest): ImportPairingsResponse => {
    let parsed: unknown;
    try {
      parsed = JSON.parse(p.json_content);
    } catch {
      fail("INVALID_INPUT", "JSON 解析失败，请检查文件格式");
    }
    const list = Array.isArray(parsed) ? parsed : (parsed as { pairings?: unknown[] })?.pairings;
    if (!Array.isArray(list)) fail("INVALID_INPUT", "未找到 pairings 数组");
    const state = st();
    let imported = 0;
    let updated = 0;
    for (const raw of list as Partial<TranslationPairing>[]) {
      if (!raw.suite_key || !raw.source_id || !state.suites.some((s) => s.suite_key === raw.suite_key)) continue;
      const ex = state.pairings.find((x) => x.suite_key === raw.suite_key && x.source_id === raw.source_id);
      if (ex) {
        Object.assign(ex, { ...raw, id: ex.id });
        updated++;
      } else {
        state.pairings.push({
          id: state.nextPairingId++, suite_key: raw.suite_key, translation_kind: raw.translation_kind ?? "nexus_overlay", source_type: raw.source_type ?? "nexus",
          source_id: raw.source_id, translation_unique_id: raw.translation_unique_id ?? null, translation_name: raw.translation_name ?? raw.source_id,
          translation_url: raw.translation_url ?? "", installed_version: raw.installed_version ?? null, latest_version: raw.latest_version ?? null,
          latest_file_id: raw.latest_file_id ?? null, latest_file_name: raw.latest_file_name ?? null, updated_at: raw.updated_at ?? null,
          endorsements: raw.endorsements ?? 0, verified_by_user: raw.verified_by_user ?? false, notes: raw.notes ?? "",
        });
        imported++;
      }
    }
    refreshAll(state);
    return { imported, updated };
  },
  download_auto_github: async (p: AutoGithubDownloadRequest): Promise<DownloadBatchResult> => {
    const state = st();
    let xs = state.suites.filter((s) => s.has_base_update && s.auto_downloadable);
    if (p.suite_keys?.length) xs = xs.filter((s) => p.suite_keys!.includes(s.suite_key));
    const job = newId("dl");
    const staged: StagingItem[] = [];
    for (let i = 0; i < xs.length; i++) {
      emit("download_progress", i, xs.length, `GitHub Release 下载：${xs[i].display_name} ${xs[i].latest_version}`, job);
      await sleep(320);
      if (p.auto_stage) {
        const item = mkStage({
          filename: `${xs[i].display_name.replace(/\s+/g, "")}-${xs[i].latest_version}.zip`, source_path: `${DATA_DIR}\\staging\\downloads\\${xs[i].github_repo?.replace("/", "_")}.zip`,
          size_bytes: Math.round(xs[i].disk_bytes * 0.4), role: "base_update", matched_suite_key: xs[i].suite_key, matched_suite_name: xs[i].display_name,
          target_category: xs[i].category, detected_version: xs[i].latest_version, manifests_found: xs[i].components.map((c) => c.unique_id), zh_files_found: [],
          nested_flattened: false, direct_cn_warning: xs[i].direct_cn_risk, target_dirs: xs[i].components.map((c) => c.rel_path), status: "ready", conflict_note: null,
        });
        state.staging.push(item);
        staged.push(item);
      }
    }
    emit("download_progress", xs.length, xs.length, `GitHub 下载完成 ${xs.length} 个`, job);
    reorderStaging(state);
    if (staged.length) emit("staging_updated", staged.length, staged.length, `暂存台新增 ${staged.length} 个归档`);
    return { job_id: job, succeeded: xs.length, failed: 0, staged_items: clone(staged), errors: [] };
  },
  download_nexus_premium: async (p: NexusPremiumDownloadRequest): Promise<DownloadBatchResult> => {
    const state = st();
    if (!state.settings.has_nexus_api_key) fail("NEXUS_KEY_REQUIRED", "尚未配置 Nexus API Key");
    if (state.settings.nexus_account_mode !== "premium")
      fail("PREMIUM_REQUIRED", "Nexus 免费账户无法通过 API 直链批量下载，请使用「Mod Manager Download」按钮触发 nxm:// 流程。", { items: p.items.length });
    const job = newId("dl");
    const staged: StagingItem[] = [];
    for (let i = 0; i < p.items.length; i++) {
      const it = p.items[i];
      const s = state.suites.find((x) => x.suite_key === it.suite_key);
      emit("download_progress", i, p.items.length, `Nexus Premium 下载：${s?.display_name ?? it.nexus_mod_id}`, job);
      await sleep(280);
      if (!s) continue;
      const item = mkStage({
        filename: `${s.display_name}-${it.nexus_mod_id}-${it.file_id}.zip`, source_path: `${DATA_DIR}\\staging\\downloads\\${it.file_id}.zip`, size_bytes: Math.round(s.disk_bytes * 0.38),
        role: it.role === "base" ? "base_update" : "overlay_translation", matched_suite_key: s.suite_key, matched_suite_name: s.display_name, target_category: s.category,
        detected_version: it.role === "base" ? s.latest_version : s.translation_pairings[0]?.latest_version ?? null, manifests_found: it.role === "base" ? s.components.map((c) => c.unique_id) : [],
        zh_files_found: it.role === "base" ? [] : ["i18n/zh.json"], nested_flattened: false, direct_cn_warning: s.direct_cn_risk && it.role === "base",
        target_dirs: s.components.map((c) => c.rel_path), status: "ready", conflict_note: null,
      });
      state.staging.push(item);
      staged.push(item);
    }
    reorderStaging(state);
    emit("download_progress", p.items.length, p.items.length, "Nexus Premium 下载完成", job);
    emit("staging_updated", staged.length, staged.length, `暂存台新增 ${staged.length} 个归档`);
    return { job_id: job, succeeded: staged.length, failed: p.items.length - staged.length, staged_items: clone(staged), errors: [] };
  },
  ingest_nxm_url: async (p: NxmIngestRequest): Promise<StagingItem> => {
    const m = /^nxm:\/\/stardewvalley\/mods\/(\d+)\/files\/(\d+)\?(.*)$/i.exec(p.nxm_url.trim());
    if (!m) fail("INVALID_INPUT", "无效的 nxm:// 链接，应形如 nxm://stardewvalley/mods/3753/files/132010?key=…&expires=…&user_id=…");
    const params = new URLSearchParams(m[3]);
    if (!params.get("key") || !params.get("expires")) fail("NEXUS_DENIED", "nxm:// 链接缺少 key / expires 参数，或已过期");
    const state = st();
    emit("nxm_received", 0, 1, `收到 nxm:// 下载请求（Mod ${m[1]} / 文件 ${m[2]}）`);
    await sleep(240);
    emit("download_progress", 1, 2, "通过 Nexus CDN 下载中…");
    await sleep(380);
    const s = state.suites.find((x) => x.nexus_mod_id === m[1]);
    const pairing = state.pairings.find((x) => x.source_type === "nexus" && x.source_id === m[1]);
    const ps = pairing ? state.suites.find((x) => x.suite_key === pairing.suite_key) : undefined;
    const item = mkStage({
      filename: `${s?.display_name ?? pairing?.translation_name ?? `Nexus-${m[1]}`}-${m[1]}-${m[2]}.zip`, source_path: `${DATA_DIR}\\staging\\nxm\\${m[2]}.zip`,
      size_bytes: 1_000_000 + (hash(m[2]) % 40_000_000),
      role: s ? "base_update" : pairing ? (pairing.translation_kind === "standalone_mod" ? "standalone_translation" : "overlay_translation") : "new_mod",
      matched_suite_key: s?.suite_key ?? ps?.suite_key ?? null, matched_suite_name: s?.display_name ?? ps?.display_name ?? null,
      target_category: s?.category ?? ps?.category ?? null, detected_version: s?.latest_version ?? pairing?.latest_version ?? null,
      manifests_found: s ? s.components.map((c) => c.unique_id) : [], zh_files_found: pairing ? ["i18n/zh.json"] : [], nested_flattened: hash(m[2]) % 3 === 0,
      direct_cn_warning: !!s?.direct_cn_risk, target_dirs: s ? s.components.map((c) => c.rel_path) : [], status: s || pairing ? "ready" : "needs_review",
      conflict_note: s || pairing ? null : "未匹配到已安装 Mod，将作为新 Mod 安装，请选择分类",
    });
    state.staging.push(item);
    reorderStaging(state);
    emit("staging_updated", 1, 1, `nxm:// 下载完成：${item.filename}`);
    return clone(item);
  },
  register_nxm_protocol: (): NxmStatus => {
    st().nxmRegistered = true;
    return { registered: true, command: `"E:\\Tools\\SDV-Mod-Manager\\SDV-Mod-Manager.exe" "%1"`, message: "已在 HKCU\\Software\\Classes\\nxm 注册便携 nxm:// 协议" };
  },
  unregister_nxm_protocol: (): NxmStatus => {
    st().nxmRegistered = false;
    return { registered: false, command: null, message: "已完整移除 nxm:// 协议注册" };
  },
  list_staging: (): StagingListResponse => ({
    watch_dir: st().settings.downloads_dir,
    watch_enabled: st().settings.watch_downloads,
    items: clone(st().staging),
  }),
  stage_archive_paths: async (p: StagePathsRequest): Promise<StagingItem[]> => {
    const state = st();
    const valid = p.paths.filter((x) => /\.(zip|7z|rar)$/i.test(x));
    if (valid.length === 0) fail("INVALID_INPUT", "仅支持 .zip / .7z / .rar 压缩包");
    const out: StagingItem[] = [];
    for (const path of valid) {
      await sleep(90);
      const filename = path.split(/[\\/]/).pop()!;
      const lower = filename.toLowerCase();
      const s = state.suites.find((x) => lower.includes(x.display_name.toLowerCase().split(" ")[0]) && x.display_name.length > 4);
      const isZh = /汉化|中文|chinese|zh|cn/i.test(filename);
      const role: StagingRole = s ? (isZh ? "overlay_translation" : "base_update") : "new_mod";
      const item = mkStage({
        filename, source_path: path, size_bytes: 400_000 + (hash(path) % 60_000_000), role,
        matched_suite_key: s?.suite_key ?? null, matched_suite_name: s?.display_name ?? null,
        target_category: s?.category ?? p.default_category ?? null, detected_version: /(\d+[.-]\d+[.-]\d+)/.exec(filename)?.[1]?.replace(/-/g, ".") ?? null,
        manifests_found: s && !isZh ? s.components.map((c) => c.unique_id) : role === "new_mod" ? [`Unknown.${filename.replace(/\W/g, "").slice(0, 12)}`] : [],
        zh_files_found: isZh ? ["i18n/zh.json"] : [], nested_flattened: hash(path) % 2 === 0, direct_cn_warning: !!s?.direct_cn_risk && !isZh,
        target_dirs: s ? s.components.map((c) => c.rel_path) : [], status: role === "new_mod" && !p.default_category ? "needs_review" : "ready",
        conflict_note: role === "new_mod" ? "新 Mod：请确认目标中文分类目录" : null,
      });
      state.staging.push(item);
      out.push(item);
    }
    reorderStaging(state);
    emit("staging_updated", out.length, out.length, `已导入 ${out.length} 个压缩包到暂存台`);
    return clone(out);
  },
  scan_downloads_folder: async (p: ScanFolderRequest): Promise<StagingItem[]> => {
    const folder = p.folder || st().settings.downloads_dir;
    await sleep(200);
    const already = new Set(st().staging.map((s) => s.filename));
    const candidates = [`${folder}\\Lookup Anything 1.47.0-541-1-47-0.zip`, `${folder}\\Generic Mod Config Menu-5098-1-15-1.zip`].filter((x) => !already.has(x.split("\\").pop()!));
    if (candidates.length === 0) return [];
    return (await handlers.stage_archive_paths({ paths: candidates, default_category: null } as never)) as StagingItem[];
  },
  update_staging_item: (p: UpdateStagingRequest): StagingItem => {
    const state = st();
    const it = state.staging.find((x) => x.stage_id === p.stage_id);
    if (!it) fail("NOT_FOUND", "暂存项不存在");
    if (p.role) it.role = p.role;
    if (p.matched_suite_key !== undefined) {
      const s = p.matched_suite_key ? state.suites.find((x) => x.suite_key === p.matched_suite_key) : null;
      it.matched_suite_key = s?.suite_key ?? null;
      it.matched_suite_name = s?.display_name ?? null;
      if (s) {
        it.target_dirs = s.components.map((c) => c.rel_path);
        it.target_category = s.category;
      }
    }
    if (p.target_category !== undefined) it.target_category = p.target_category || null;
    // V1.5 P.4：Portraiture 立绘包的确认、改目标文件夹名、勾选并列子包、没装 Portraiture 时仍然放进去
    const pp = it.portraiture_pack;
    if (pp) {
      if (p.allow_without_portraiture != null) pp.allow_without_portraiture = p.allow_without_portraiture;
      for (const f of pp.folders) {
        if (p.portraiture_folder_selections && f.sub_id in p.portraiture_folder_selections) f.selected = !!p.portraiture_folder_selections[f.sub_id];
        const name = p.portraiture_folder_names?.[f.sub_id];
        if (name != null) {
          const cleaned = name.trim().replace(/[. ]+$/, "");
          if (!cleaned || /[\\/:*?"<>|]/.test(cleaned)) fail("INVALID_INPUT", "文件夹名不能为空，也不能有 \\ / : * ? \" < > |");
          if (["vanilla", "hdp", "none"].includes(cleaned.toLowerCase())) fail("INVALID_INPUT", "Portraiture 目标文件夹名不能使用保留名 Vanilla / HDP / none");
          f.target_folder = cleaned;
        }
      }
      const seen = new Set<string>();
      for (const f of pp.folders) if (f.selected && seen.has(f.target_folder.toLowerCase())) fail("INVALID_INPUT", "同一立绘包勾选的多个目标文件夹不能重名");
      else if (f.selected) seen.add(f.target_folder.toLowerCase());
      if (p.confirm_portraiture_pack != null) pp.confirmed = p.confirm_portraiture_pack;
      it.target_dirs = pp.folders.filter((f) => f.selected).map((f) => `${pp.portraiture_rel_path}/Portraits/${f.target_folder}`);
    }
    if (p.sub_target_selections && it.sub_targets?.length) {
      for (const stItem of it.sub_targets) {
        if (!(stItem.sub_id in p.sub_target_selections)) continue;
        const sel = !!p.sub_target_selections[stItem.sub_id];
        if (sel && ["skipped_not_installed", "ambiguous", "skipped_by_user"].includes(stItem.match_status)) fail("INVALID_INPUT", "未安装或未确定目标的子项不能勾选安装");
        if (!sel && stItem.match_status === "ambiguous") {
          stItem.match_status = "skipped_by_user";
          stItem.note = "你选择了不装这一项";
        }
        stItem.selected = sel;
      }
      it.target_dirs = it.sub_targets.filter((x) => x.selected && x.target_rel_path).map((x) => x.target_rel_path!);
    }
    if (p.sub_target_overrides && it.sub_targets?.length) {
      for (const [subId, target] of Object.entries(p.sub_target_overrides)) {
        const sub = it.sub_targets.find((x) => x.sub_id === subId);
        const owner = st().suites.find((x) => x.suite_key === target || x.components.some((c) => c.rel_path === target));
        if (!sub || !owner) fail("NOT_FOUND", "没找到要装到的模组");
        Object.assign(sub, { matched_suite_key: owner.suite_key, matched_suite_name: owner.display_name, target_rel_path: owner.components[0].rel_path, match_status: "matched", selected: true, note: null, added_keys: 18, diff_summary: "新增 18 条中文" });
      }
      it.target_dirs = it.sub_targets.filter((x) => x.selected && x.target_rel_path).map((x) => x.target_rel_path!);
    }
    const ppUnready =
      it.role === "portraiture_pack" && !(pp && pp.confirmed && (pp.portraiture_installed || pp.allow_without_portraiture) && pp.folders.some((f) => f.selected));
    const needs = it.role === "portraiture_pack"
      ? ppUnready
      : it.sub_targets?.length
        ? it.sub_targets.some((x) => x.match_status === "ambiguous")
        : (it.role === "new_mod" && !it.target_category) || it.role === "unknown" || (it.role !== "new_mod" && !it.matched_suite_key);
    if (it.status !== "installed") it.status = needs ? "needs_review" : it.direct_cn_warning ? "needs_review" : "ready";
    if (it.role === "new_mod" && it.target_category) it.target_dirs = [`${it.target_category}/${it.filename.replace(/[-\d.]+\.(zip|7z|rar)$/i, "").trim()}`];
    reorderStaging(state);
    return clone(it);
  },
  remove_staging_item: (p: StageIdPayload): SimpleOk => {
    const state = st();
    if (!state.staging.some((x) => x.stage_id === p.stage_id)) fail("NOT_FOUND", "暂存项不存在");
    state.staging = state.staging.filter((x) => x.stage_id !== p.stage_id);
    reorderStaging(state);
    return { ok: true };
  },
  apply_staging: async (p: ApplyStagingRequest): Promise<InstallJobReport> => {
    const state = st();
    if (!p.dry_run) guardGame();
    const items = state.staging.filter((x) => p.stage_ids.includes(x.stage_id)).sort((a, b) => a.order_index - b.order_index);
    if (items.length === 0) fail("INVALID_INPUT", "未选择任何暂存项");
    const job_id = newId("job");
    const results: InstallActionResult[] = [];
    const undos: (() => void)[] = [];
    const changelogs: InstallChangelogRecord[] = [];
    for (let i = 0; i < items.length; i++) {
      const it = items[i];
      emit("install_progress", i, items.length, `${p.dry_run ? "预演" : "安装"} ${it.filename}`, job_id);
      await sleep(p.dry_run ? 80 : 240);
      const base = { stage_id: it.stage_id, filename: it.filename, role: it.role, target_dirs: it.target_dirs, preserved_configs: 0, merged_i18n_keys: 0 };
      if (it.status === "installed") {
        results.push({ ...base, status: "blocked", message: "该暂存项已安装过" });
        continue;
      }
      if (it.direct_cn_warning && !p.allow_direct_cn_overwrite) {
        results.push({ ...base, status: "blocked", message: "DIRECT_CN_GUARD：当前为直改 content.json 汉化，未勾选允许覆盖，已拦截" });
        continue;
      }
      if (it.role === "new_mod" && !it.target_category) {
        results.push({ ...base, status: "error", message: "新 Mod 未选择目标中文分类目录" });
        continue;
      }
      if (it.role === "unknown") {
        results.push({ ...base, status: "error", message: "无法识别归档角色，请手动指定" });
        continue;
      }
      if (it.role === "portraiture_pack") {
        const pp = it.portraiture_pack;
        if (!pp || it.status !== "ready") {
          results.push({ ...base, status: "blocked", message: "Portraiture 立绘包还没确认，先在待安装里点确认" });
          continue;
        }
        if (!p.dry_run) {
          const sel = pp.folders.filter((f) => f.selected);
          for (const f of sel) mockAddHdFolder(f.target_folder, f.matched_npcs);
          it.status = "installed";
          undos.push(() => {
            for (const f of sel) mockRemoveHdFolder(f.target_folder);
            it.status = "ready";
          });
          syncLooks(state);
        }
        results.push({ ...base, status: p.dry_run ? "dry_run" : "installed", message: `${p.dry_run ? "将装到" : "已装到"} ${it.target_dirs.join("、")}，高清立绘列表已更新` });
        continue;
      }
      const s = it.matched_suite_key ? state.suites.find((x) => x.suite_key === it.matched_suite_key) : undefined;
      const preserved = s ? s.components.filter((c) => c.has_config).length : 0;
      const diffs: I18nWordingDiffItem[] = [];
      if (!p.dry_run && it.sub_targets?.length) {
        for (const sub of it.sub_targets.filter((x) => x.selected && x.matched_suite_key)) {
          const ss = state.suites.find((x) => x.suite_key === sub.matched_suite_key);
          if (sub.wording_diff_keys > 0) diffs.push(...mockWordingDiffs(state, ss, sub.target_rel_path ?? "").slice(0, sub.wording_diff_keys));
          for (const tp of state.pairings.filter((x) => x.suite_key === sub.matched_suite_key)) {
            const prev = [tp.installed_version, tp.installed_file_id] as const;
            tp.installed_version = tp.latest_version;
            tp.installed_file_id = tp.latest_file_id;
            undos.push(() => ([tp.installed_version, tp.installed_file_id] = [prev[0], prev[1] ?? null]));
          }
        }
      }
      const merged = it.zh_files_found.length ? 40 + (hash(it.filename) % 400) : 0;
      if (!p.dry_run) {
        if (it.role === "base_update" && s && it.detected_version) {
          const prev = s.installed_version;
          changelogs.push(changelogRecord(state, s, prev, it.detected_version));
          s.installed_version = it.detected_version;
          s.components.forEach((c) => (c.installed_version = it.detected_version!));
          undos.push(() => {
            s.installed_version = prev;
            s.components.forEach((c) => (c.installed_version = prev));
          });
        } else if ((it.role === "overlay_translation" || it.role === "standalone_translation") && s) {
          if ((p.i18n_strategy || state.settings.default_i18n_strategy) === "merge_missing") diffs.push(...mockWordingDiffs(state, s, it.target_dirs[0] ?? ""));
          for (const tp of s.translation_pairings) {
            const real = state.pairings.find((x) => x.id === tp.id)!;
            const prev = real.installed_version;
            real.installed_version = real.latest_version;
            undos.push(() => (real.installed_version = prev));
          }
          for (const c of s.components) {
            const store = state.i18n.get(c.unique_id + "@" + i18nKeyPath(c));
            if (!store) continue;
            const snapshot = clone(store.entries);
            store.entries.forEach((e) => {
              if (e.status !== "translated") {
                e.zh_value = poolTranslate(e.en_value);
                e.status = "translated";
              }
            });
            undos.push(() => (store.entries = snapshot));
          }
        } else if (it.role === "new_mod" && it.target_category) {
          const name = it.filename.replace(/[-\d.]+\.(zip|7z|rar)$/i, "").replace(/-\d+$/, "").trim() || it.filename;
          const ids = it.manifests_found.length ? it.manifests_found : [`New.${name.replace(/\W/g, "")}`];
          const seed: SuiteSeed = {
            name, cat: it.target_category, author: "Unknown", ver: it.detected_version ?? "1.0.0", tier: "normal",
            loc: it.zh_files_found.length ? "builtin_i18n" : "untranslated",
            comps: ids.map((id, idx) => ({ id, folder: idx === 0 ? name : `${name}/${id}`, kb: Math.round(it.size_bytes / 1024 / ids.length), i18n: it.zh_files_found.length ? 20 : 0, zh: "full", sub: idx > 0 })),
            load: 80,
          };
          const ns = suiteFromSeed(seed, `local:${ids[0].toLowerCase()}#${Date.now().toString(36)}`);
          state.suites.push(ns);
          undos.push(() => (state.suites = state.suites.filter((x) => x !== ns)));
        }
        const prevStatus = it.status;
        it.status = "installed";
        undos.push(() => (it.status = prevStatus));
      }
      results.push({
        ...base, status: p.dry_run ? "dry_run" : "installed", preserved_configs: preserved, merged_i18n_keys: merged,
        skipped_wording_diff_count: diffs.length, wording_diffs: diffs,
        message: p.dry_run
          ? `将写入 ${it.target_dirs.length || 1} 个目录${preserved ? `，保留 ${preserved} 个 config.json` : ""}${merged ? `，三路合并 ${merged} 条 i18n 键（${p.i18n_strategy}）` : ""}`
          : `已安装${it.nested_flattened ? "（已自动拆平嵌套目录）" : ""}${preserved ? `，保留 ${preserved} 个 config.json` : ""}${merged ? `，合并 ${merged} 条 i18n 键` : ""}`,
      });
    }
    emit("install_progress", items.length, items.length, p.dry_run ? "预演完成" : "安装完成", job_id);
    const installed = results.filter((r) => r.status === "installed").length;
    const allDiffs = results.flatMap((r) => r.wording_diffs ?? []);
    if (!p.dry_run && allDiffs.length) state.wordingDiffsByJob.set(job_id, allDiffs);
    const report: InstallJobReport = {
      skipped_wording_diff_count: allDiffs.length,
      job_id, dry_run: p.dry_run, installed_count: p.dry_run ? results.filter((r) => r.status === "dry_run").length : installed,
      blocked_count: results.filter((r) => r.status === "blocked").length, error_count: results.filter((r) => r.status === "error").length,
      backup_path: p.dry_run ? null : `${DATA_DIR}\\backups\\${job_id}.zip`, results,
    };
    if (!p.dry_run && installed > 0) {
      state.jobs.unshift({
        job_id, job_type: "install", summary: `事务安装 ${installed} 项：${results.filter((r) => r.status === "installed").map((r) => r.filename).slice(0, 2).join("、")}${installed > 2 ? " 等" : ""}`,
        affected_count: installed, status: report.blocked_count + report.error_count > 0 ? "partial" : "completed", can_rollback: true,
        duration_ms: 240 * items.length, created_at: iso(), details_json: JSON.stringify({ backup_path: report.backup_path, i18n_strategy: p.i18n_strategy, changelogs }),
      });
      state.undo.set(job_id, { undo: () => undos.reverse().forEach((u) => u()) });
      refreshAll(state);
    }
    return report;
  },
  create_vault_snapshot: async (p: VaultSnapshotRequest): Promise<VaultSnapshotSummary> => {
    const state = st();
    if (!p.label.trim()) fail("INVALID_INPUT", "快照名称不能为空");
    await sleep(420);
    const mod_count = state.suites.reduce((n, s) => n + s.component_count, 0);
    const snap: VaultSnapshotSummary = {
      snapshot_id: newId("vault"), label: p.label.trim(), source: "manager_vault", mod_count, file_count: mod_count * 3 + 52,
      size_bytes: 40_000_000 + mod_count * 2100, created_at: iso(), path: `${DATA_DIR}\\vault\\${Date.now()}`,
    };
    state.vault.unshift(snap);
    return clone(snap);
  },
  list_vault_snapshots: (): VaultSnapshotSummary[] => clone(st().vault),
  get_i18n_diff: (p: SuiteKeyPayload): I18nDiffResponse => {
    const s = findSuite(p.suite_key);
    const components: I18nComponentDiff[] = [];
    for (const c of s.components) {
      const store = st().i18n.get(c.unique_id + "@" + i18nKeyPath(c));
      if (!store) continue;
      const missing = store.entries.filter((e) => e.status === "missing").length;
      const changed = store.entries.filter((e) => e.status === "changed_en").length;
      const total = store.entries.length;
      components.push({
        unique_id: c.unique_id, component_name: c.name, rel_path: c.rel_path, file: store.file, zh_file: store.zh_file,
        missing_keys: missing, changed_en_keys: changed, preserved_keys: total - missing - changed, total_keys: total,
        coverage_pct: total ? Math.round(((total - missing) / total) * 1000) / 10 : 100, entries: clone(store.entries),
      });
    }
    return { suite_key: s.suite_key, display_name: s.display_name, components };
  },
  update_i18n_entry: (p: UpdateI18nEntryRequest): SimpleOk => {
    guardGame();
    const state = st();
    for (const s of state.suites)
      for (const c of s.components) {
        if (c.unique_id !== p.unique_id) continue;
        const store = state.i18n.get(c.unique_id + "@" + i18nKeyPath(c));
        const e = store?.entries.find((x) => x.key === p.key);
        if (!e) continue;
        e.zh_value = p.value;
        e.status = p.value.trim() ? "translated" : "missing";
        refreshAll(state);
        return { ok: true, message: `已写回 ${c.rel_path}/i18n/zh.json` };
      }
    fail("NOT_FOUND", `未找到词条 ${p.key}`);
  },
  translate_i18n: async (p: TranslateI18nRequest): Promise<TranslateI18nResponse> => {
    const state = st();
    if (!p.dry_run) guardGame();
    const engine_used = p.engine === "auto" ? (state.settings.has_llm_api_key ? `openai_compatible (${state.settings.llm_model})` : "mymemory") : p.engine === "ollama" ? `ollama (${state.settings.ollama_model})` : p.engine === "openai_compatible" ? `openai_compatible (${state.settings.llm_model})` : "mymemory";
    if (p.engine === "openai_compatible" && !state.settings.has_llm_api_key) fail("INVALID_INPUT", "未配置 LLM API Key，请先在便携设置中填写");
    const items: TranslatedPreviewItem[] = [];
    const targets: { e: I18nEntryDiff; zh: string }[] = [];
    const job_id = newId("tr");
    for (const key of p.suite_keys) {
      const s = findSuite(key);
      for (const c of s.components) {
        const store = state.i18n.get(c.unique_id + "@" + i18nKeyPath(c));
        if (!store) continue;
        for (const e of store.entries) {
          if (items.length >= p.max_keys) break;
          if (e.status === "missing" || (p.mode === "refresh_changed" && e.status === "changed_en")) {
            const zh = poolTranslate(e.en_value);
            items.push({ unique_id: c.unique_id, file: store.zh_file, key: e.key, en_value: e.en_value, old_zh: e.zh_value, new_zh: zh });
            targets.push({ e, zh });
          }
        }
      }
    }
    for (let i = 0; i <= 4; i++) {
      emit("translate_progress", Math.round((items.length * i) / 4), items.length, `${engine_used} 控制符保护翻译中…`, job_id);
      await sleep(110);
    }
    if (!p.dry_run && targets.length) {
      const snapshot = targets.map((t) => ({ e: t.e, zh: t.e.zh_value, st: t.e.status }));
      for (const t of targets) {
        t.e.zh_value = t.zh;
        t.e.status = "translated";
      }
      recordJob({ job_type: "translate", summary: `机翻补全 ${targets.length} 条词条（${engine_used}）`, affected_count: targets.length, can_rollback: true, duration_ms: 110 * 5 }, () => {
        for (const x of snapshot) {
          x.e.zh_value = x.zh;
          x.e.status = x.st;
        }
      });
      refreshAll(state);
    }
    return { job_id, dry_run: p.dry_run, engine_used, translated_count: items.length, items };
  },
  list_jobs: (): JobRecord[] => clone(st().jobs),
  rollback_job: async (p: JobIdPayload): Promise<JobReport> => {
    guardGame();
    const state = st();
    const job = state.jobs.find((j) => j.job_id === p.job_id);
    if (!job) fail("NOT_FOUND", "事务不存在");
    if (!job.can_rollback || job.status === "rolled_back") fail("INVALID_INPUT", "该事务不可回滚或已回滚");
    await sleep(260);
    state.undo.get(job.job_id)?.undo();
    state.undo.delete(job.job_id);
    job.status = "rolled_back";
    job.can_rollback = false;
    const rid = recordJob({ job_type: "rollback", summary: `回滚：${job.summary}`, affected_count: job.affected_count, can_rollback: false, duration_ms: 260 });
    refreshAll(state);
    return { job_id: rid, status: "completed", affected_count: job.affected_count, message: `已完整回滚「${job.summary}」` };
  },


  // G. 互斥单选组 & 建档向导
  list_exclusive_groups: (): ExclusiveGroup[] => st().groups.map((g) => groupView(st(), g)),
  save_exclusive_group: (p: SaveExclusiveGroupRequest): ExclusiveGroup => {
    const state = st();
    if (!p.name.trim()) fail("INVALID_INPUT", "互斥组名称不能为空");
    const members = [...new Set(p.member_suite_keys)].filter((k) => state.suites.some((s) => s.suite_key === k));
    if (p.id) {
      const g = state.groups.find((x) => x.id === p.id);
      if (!g) fail("NOT_FOUND", "互斥组不存在");
      Object.assign(g, { name: p.name.trim(), description: p.description, icon: p.icon || g.icon, allow_none: p.allow_none, member_suite_keys: members });
      return groupView(state, g);
    }
    const g = { id: newId("group"), name: p.name.trim(), description: p.description, icon: p.icon || "layers", allow_none: p.allow_none, is_builtin: false, member_suite_keys: members };
    state.groups.push(g);
    return groupView(state, g);
  },
  delete_exclusive_group: (p: ExclusiveGroupIdPayload): SimpleOk => {
    const state = st();
    const g = state.groups.find((x) => x.id === p.group_id);
    if (!g) fail("NOT_FOUND", "互斥组不存在");
    if (g.is_builtin) fail("INVALID_INPUT", "内置互斥组不可删除，可清空成员");
    state.groups = state.groups.filter((x) => x.id !== p.group_id);
    return { ok: true, message: `已删除互斥组「${g.name}」（不影响任何 Mod 文件）` };
  },
  select_exclusive_option: async (p: SelectExclusiveOptionRequest): Promise<ExclusiveSelectResult> => {
    if (!p.dry_run) guardGame();
    await sleep(80);
    return applySelection(st(), p.group_id, p.selected_suite_key, !!p.dry_run);
  },
  suggest_exclusive_candidates: async (p: SuggestExclusiveRequest): Promise<ExclusiveCandidate[]> => {
    await sleep(160);
    // 模拟 Rust 端 Content Patcher「Action + Target」解析：tag 命中 = 真实 AST 命中（高置信），
    // 名称命中 = 启发式补充（中低置信）。已排除前置框架、纯汉化包、非 CP 包与 AT 不冲突贴图包。
    const rules: Record<SuggestExclusiveRequest["preset_kind"], { tag: string; re: RegExp; not?: RegExp; reason: string; weak: string }> = {
      farm_map: {
        tag: "农场地图", re: /farm(?!er|house| cave)|农场/i, not: /greenhouse|cellar|cave|interior/i,
        reason: "CP Load/EditMap → Maps/Farm*（整张农场地图替换）· FarmType 注册", weak: "名称含 Farm，未检出 Maps/Farm 整图替换",
      },
      greenhouse: {
        tag: "温室地图", re: /greenhouse|温室/i,
        reason: "CP Load → Maps/Greenhouse（整张温室地图替换）", weak: "名称含 Greenhouse，仅局部 EditMap",
      },
      interior: {
        tag: "农舍室内", re: /farmhouse|cellar|cave|interior|农舍|酒窖|洞穴/i,
        reason: "CP EditMap → Maps/FarmHouse*, Maps/Cellar, Maps/FarmCave（室内整图替换）", weak: "名称含 Interior，可能仅修改家具贴图",
      },
      ui_theme: {
        tag: "UI 美化", re: /interface|\bUI\b|cursors|menu/i,
        reason: "CP Load → LooseSprites/Cursors*, Maps/MenuTiles*（整套界面贴图）", weak: "名称含 UI / Cursors，仅部分覆盖 LooseSprites",
      },
      recolor: {
        tag: "重色调", re: /recolou?r|重色|pastoral/i,
        reason: "CP Load → Maps/*_tiles, TerrainFeatures/*（全局地图重色调）", weak: "名称含 Recolor，覆盖少量 TileSheets",
      },
      portrait: {
        tag: "人物立绘", re: /portrait|立绘|DSV|diverse/i,
        reason: "CP Load → Portraits/*（批量替换原版立绘）", weak: "名称含 Portraits，仅替换少量立绘",
      },
      building: {
        tag: "建筑外观", re: /building|建筑|medieval/i,
        reason: "CP Load → Buildings/*（建筑外观整图替换）", weak: "名称含 Buildings，仅局部 EditImage",
      },
    };
    const r = rules[p.preset_kind];
    const presetTags = new Set(Object.values(rules).map((x) => x.tag));
    const isCp = (s: ModSuite) => s.components.some((c) => c.dependencies.some((d) => d.is_content_pack_for));
    const usesAt = (s: ModSuite) => s.components.some((c) => c.dependencies.some((d) => d.unique_id === "PeacefulEnd.AlternativeTextures"));
    return st()
      .suites.filter((s) => s.priority_tier !== "framework" && !/汉化/.test(s.display_name) && isCp(s) && !usesAt(s))
      .filter((s) => (r.not ? !r.not.test(s.display_name) : true))
      .map((s) => {
        const strong = s.tags.includes(r.tag);
        // 名称启发式命中但已被其它分类的 AST 精准命中 → 不串台（如温室 / 酒窖不再混入农场地图）
        if (!strong && (!r.re.test(s.display_name) || s.tags.some((t) => presetTags.has(t)))) return null;
        const h = hash(`${p.preset_kind}:${s.suite_key}`);
        const confidence = strong ? 0.9 + (h % 8) / 100 : 0.7 + (h % 18) / 100;
        return {
          suite_key: s.suite_key, display_name: s.display_name, category: s.category,
          reason: strong ? r.reason : r.weak,
          confidence: Math.round(confidence * 100) / 100,
        };
      })
      .filter((c): c is ExclusiveCandidate => !!c)
      .sort((a, b) => b.confidence - a.confidence)
      .slice(0, 14);
  },
  create_playthrough_profile: async (p: CreatePlaythroughRequest): Promise<PlaythroughCreateResult> => {
    const state = st();
    const prof = (await handlers.create_profile({
      name: p.name, description: p.description, color: p.color, bound_save_folder: p.bound_save_folder, clone_from_profile_id: p.clone_from_profile_id,
    } as never)) as ModProfile;
    const snap = state.profileStates.get(prof.id)!;
    for (const [gid, sel] of Object.entries(p.exclusive_selections)) {
      const g = state.groups.find((x) => x.id === gid);
      if (!g) continue;
      for (const key of g.member_suite_keys) {
        const s = state.suites.find((x) => x.suite_key === key);
        s?.components.forEach((c) => (snap[c.unique_id] = key === sel));
      }
    }
    const real = state.profiles.find((x) => x.id === prof.id)!;
    const v = Object.values(snap);
    real.enabled_count = v.filter(Boolean).length;
    real.disabled_count = v.filter((x) => !x).length;
    let switch_report: ProfileSwitchReport | null = null;
    if (p.activate_now) switch_report = (await handlers.switch_profile({ profile_id: prof.id, dry_run: false } as never)) as ProfileSwitchReport;
    return { profile: clone(state.profiles.find((x) => x.id === prof.id)!), switch_report };
  },

  // H. 封面头像
  get_avatar_batch: (p: SuiteKeysPayload): Record<string, string> => {
    const state = st();
    const out: Record<string, string> = {};
    for (const k of p.suite_keys) {
      const custom = state.customAvatars.get(k);
      if (custom) out[k] = custom;
      else if (state.cachedThumbs.has(k)) out[k] = sceneSvg(k);
    }
    return out;
  },
  set_suite_avatar: (p: SetSuiteAvatarRequest): AvatarResult => {
    const state = st();
    const s = findSuite(p.suite_key);
    if (p.source_path) {
      if (!/\.(png|jpe?g|webp)$/i.test(p.source_path)) fail("INVALID_INPUT", "仅支持 .png / .jpg / .jpeg / .webp 图片");
      const url = sceneSvg(p.source_path + s.suite_key, s.display_name.slice(0, 2).toUpperCase());
      state.customAvatars.set(s.suite_key, url);
      refreshAll(state);
      return { suite_key: s.suite_key, data_url: url, source: "custom" };
    }
    state.customAvatars.delete(s.suite_key);
    refreshAll(state);
    const cached = state.cachedThumbs.has(s.suite_key) ? sceneSvg(s.suite_key) : null;
    return { suite_key: s.suite_key, data_url: cached, source: cached ? "cached_nexus" : "none" };
  },
  sync_nexus_thumbnails: async (p: SyncThumbnailsRequest): Promise<SyncThumbnailsResult> => {
    const state = st();
    const targets = state.suites.filter((s) => s.nexus_mod_id && (!p.suite_keys?.length || p.suite_keys.includes(s.suite_key)));
    const job_id = newId("thumb");
    let fetched = 0;
    let downloaded = 0;
    let failed = 0;
    for (let i = 0; i < targets.length; i++) {
      const s = targets[i];
      if (hash(s.suite_key) % 23 === 0) {
        failed++;
      } else {
        if (!s.thumbnail_url) fetched++;
        s.thumbnail_url = sceneSvg(s.suite_key);
        if (p.download_local_cache && !state.cachedThumbs.has(s.suite_key)) {
          state.cachedThumbs.add(s.suite_key);
          downloaded++;
        }
      }
      if (i % 40 === 0) {
        emit("download_progress", i, targets.length, `同步 Nexus 封面图（GraphQL v2 批量查询）…`, job_id);
        await sleep(70);
      }
    }
    emit("download_progress", targets.length, targets.length, `封面同步完成：新增 ${fetched} 个 URL，缓存 ${downloaded} 张`, job_id);
    refreshAll(state);
    return { job_id, fetched_urls: fetched, downloaded_files: downloaded, failed };
  },

  // I. config.json 可视化配置
  get_mod_configs: (p: SuiteKeyPayload): SuiteConfigsResponse => {
    const state = st();
    const s = findSuite(p.suite_key);
    return { suite_key: s.suite_key, display_name: s.display_name, configs: s.components.map((c) => configFile(state, c)) };
  },
  save_mod_config: async (p: SaveModConfigRequest): Promise<ModConfigFile> => {
    guardGame();
    const state = st();
    const c = findComponent(state, p.unique_id);
    if (!c.has_config) fail("NOT_FOUND", "该组件尚未生成 config.json");
    const x = configStore(state, c);
    let next: Record<string, unknown>;
    if (p.raw_json !== null && p.raw_json !== undefined) {
      try {
        const parsed: unknown = JSON.parse(p.raw_json);
        if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) fail("INVALID_INPUT", "config.json 顶层必须是对象 {}");
        next = parsed as Record<string, unknown>;
      } catch (e) {
        if (e && typeof e === "object" && "error" in e) throw e;
        fail("INVALID_INPUT", `JSON 语法错误：${e instanceof Error ? e.message : String(e)}`);
      }
    } else {
      next = { ...x.data, ...(p.entries ?? {}) };
    }
    await sleep(90);
    x.backup = clone(x.data);
    x.data = next;
    return configFile(state, c);
  },
  restore_mod_config_backup: (p: UniqueIdPayload): ModConfigFile => {
    guardGame();
    const state = st();
    const c = findComponent(state, p.unique_id);
    const x = configStore(state, c);
    if (!x.backup) fail("NOT_FOUND", "没有可恢复的 config.json 备份");
    const cur = x.data;
    x.data = x.backup;
    x.backup = cur;
    return configFile(state, c);
  },

  // J. V1.1 素材预览 & 互斥画风并排对比
  list_suite_preview_assets: async (p: PreviewAssetsRequest): Promise<SuitePreviewResponse> => {
    const state = st();
    const s = findSuite(p.suite_key);
    await sleep(60);
    const { kind, items } = buildAssets(state, s);
    const counts = new Map<string, number>();
    for (const it of items) counts.set(it.group, (counts.get(it.group) ?? 0) + 1);
    const groups: PreviewAssetGroup[] = [...counts].map(([name, count]) => ({ name, count }));
    const max = Math.max(1, p.max_items ?? 200);
    // 立绘 / 地图包通常还带有大量非预览 PNG（行走图、图块），计入总数但不列出
    const extra = kind === "portrait" ? items.length : kind === "map_cover" ? 18 : 0;
    return {
      suite_key: s.suite_key, display_name: s.display_name, preview_kind: kind, ...covers(state, s, kind),
      total_png_count: items.length + extra, groups, items: items.slice(0, max),
    };
  },
  read_preview_images: async (p: ReadPreviewImagesRequest): Promise<Record<string, string>> => {
    const state = st();
    const s = findSuite(p.suite_key);
    if (p.asset_ids.length > 64) fail("INVALID_INPUT", "单次最多读取 64 张预览图");
    if (p.asset_ids.some((id) => !state.assets.has(id))) buildAssets(state, s);
    await sleep(30 + p.asset_ids.length * 4);
    const out: Record<string, string> = {};
    for (const id of p.asset_ids) {
      const spec = state.assets.get(id);
      if (spec && spec.suite_key === s.suite_key) out[id] = assetDataUrl(spec);
    }
    return out;
  },
  get_exclusive_comparison: async (p: ExclusiveGroupIdPayload): Promise<ExclusiveComparisonResponse> => {
    const state = st();
    const g = state.groups.find((x) => x.id === p.group_id);
    if (!g) fail("NOT_FOUND", "互斥组不存在");
    await sleep(120);
    const suites = g.member_suite_keys.map((k) => state.suites.find((s) => s.suite_key === k)).filter((s): s is ModSuite => !!s);
    const built = suites.map((s) => ({ s, ...buildAssets(state, s) }));
    const portraitMode = built.length >= 2 && built.every((b) => b.kind === "portrait");
    const subjectCount = new Map<string, number>();
    if (portraitMode) for (const b of built) for (const n of new Set(b.items.map((i) => i.group))) subjectCount.set(n, (subjectCount.get(n) ?? 0) + 1);
    const shared = NPC_ORDER.filter((n) => (subjectCount.get(n) ?? 0) >= 2);
    const members: ExclusiveCompareMember[] = built.map(({ s, kind, items }) => {
      let picks: PreviewAssetItem[];
      if (portraitMode) {
        picks = shared
          .map((n) => items.find((i) => i.group === n && !/Beach/.test(i.rel_path) && (!/_(Summer|Fall|Winter)\.png$/.test(i.rel_path))))
          .filter((i): i is PreviewAssetItem => !!i);
      } else {
        picks = items.filter((i) => i.group !== "Preview").slice(0, 4);
      }
      const samples: CompareSampleTile[] = picks.map((i) => ({
        subject: i.group === "Tilesheets" || i.group === "assets" ? i.label : portraitMode ? i.group : i.label,
        asset_id: i.asset_id, data_url: assetDataUrl(state.assets.get(i.asset_id)!), width: i.width, height: i.height,
        is_portrait_sheet: i.is_portrait_sheet, is_pixel_art: i.is_pixel_art,
      }));
      return {
        suite_key: s.suite_key, display_name: s.display_name, category: s.category, enabled: s.enabled_state !== "disabled",
        ...covers(state, s, kind), total_png_count: items.length, samples,
      };
    });
    return { group_id: g.id, group_name: g.name, compare_mode: portraitMode ? "portrait_matrix" : "cover_cards", shared_subjects: portraitMode ? shared : [], members };
  },

  // K. V1.1 小白指南 / 中文笔记 / 全局快捷键雷达
  get_suite_guide: async (p: SuiteGuideRequest): Promise<SuiteGuideResponse> => {
    const state = st();
    const s = findSuite(p.suite_key);
    const seed = GUIDE_SEEDS[s.primary_unique_id];
    let summary = state.nexusSummaries.get(s.suite_key) ?? seed?.nexus ?? null;
    if (p.fetch_remote_summary && !summary) {
      if (!s.nexus_mod_id) fail("NOT_FOUND", "该 Mod 没有 Nexus 编号，无法拉取简介");
      await sleep(420);
      summary = englishNexusSummary(s);
      state.nexusSummaries.set(s.suite_key, summary);
    }
    const raw = scanHotkeys(state);
    const owners = enabledBindingOwners(raw);
    const mine = raw.filter((r) => r.suite.suite_key === s.suite_key);
    const hotkeys: ModHotkeyItem[] = mine.map((r) => ({
      unique_id: r.comp.unique_id, component_name: r.comp.name, config_key: r.config_key, binding: r.binding,
      normalized_binding: r.normalized, label_zh: r.label_zh, is_unbound: r.unbound,
      conflict_with: r.unbound ? [] : [...(owners.get(r.normalized) ?? new Map<string, string>())].filter(([k]) => k !== s.suite_key).map(([, n]) => n),
    }));
    return {
      suite_key: s.suite_key, display_name: s.display_name, author: s.author, installed_version: s.installed_version,
      manifest_description: seed?.desc ?? genericDescription(s), nexus_summary: summary,
      readme_filename: seed?.readme?.file ?? null, readme_excerpt: seed?.readme?.text ?? null,
      user_note: state.notes.get(s.suite_key) ?? seed?.note ?? "", beginner_tips: beginnerTips(s, mine), hotkeys,
      summary_zh: s.summary_zh ?? null, summary_zh_source: s.summary_zh ? state.summaryZhSource.get(s.suite_key) ?? "translated" : null,
    };
  },
  save_suite_note: async (p: SaveSuiteNoteRequest): Promise<SimpleOk> => {
    const s = findSuite(p.suite_key);
    if (p.note.length > 2000) fail("INVALID_INPUT", "笔记最多 2000 字");
    await sleep(60);
    st().notes.set(s.suite_key, p.note.trim());
    return { ok: true, message: p.note.trim() ? `已保存「${s.display_name}」的中文笔记` : "已清空笔记" };
  },
  list_all_hotkeys: async (): Promise<GlobalHotkeysResponse> => {
    const state = st();
    await sleep(80);
    const raw = scanHotkeys(state).filter((r) => !r.unbound);
    const owners = enabledBindingOwners(raw);
    const items: GlobalHotkeyEntry[] = raw.map((r) => ({
      suite_key: r.suite.suite_key, display_name: r.suite.display_name, category: r.suite.category, enabled: r.comp.enabled,
      unique_id: r.comp.unique_id, component_name: r.comp.name, config_key: r.config_key, binding: r.binding,
      normalized_binding: r.normalized, label_zh: r.label_zh, has_conflict: r.comp.enabled && (owners.get(r.normalized)?.size ?? 0) > 1,
    }));
    items.sort((a, b) => Number(b.has_conflict) - Number(a.has_conflict) || a.display_name.localeCompare(b.display_name) || a.config_key.localeCompare(b.config_key));
    const conflicts: HotkeyConflictGroup[] = [...owners]
      .filter(([, o]) => o.size > 1)
      .map(([norm]) => {
        const entries = items.filter((i) => i.normalized_binding === norm && i.has_conflict);
        return { normalized_binding: norm, display_binding: raw.find((r) => r.normalized === norm)!.display, entries };
      })
      .sort((a, b) => a.display_binding.localeCompare(b.display_binding));
    return { total_hotkeys: items.length, enabled_hotkeys: items.filter((i) => i.enabled).length, conflict_count: conflicts.length, items, conflicts };
  },

  // L. V1.1.1 N 网在线检索 & 本体 + 适配汉化联动安装
  search_nexus_mods: async (p: NexusSearchRequest): Promise<NexusSearchResponse> => {
    const state = st();
    const query = p.query.trim();
    if (!query) fail("INVALID_INPUT", "请输入关键词、N 网尾号或 Nexus 链接");
    await sleep(260);
    const page = Math.max(1, p.page ?? 1);
    const page_size = Math.min(50, Math.max(1, p.page_size ?? 10));
    const id = parseNexusId(query);
    let found: NexusCatalogSeed[];
    if (id) {
      const c = catalogFor(state, id);
      found = c ? [c] : [];
    } else {
      const tokens = query.toLowerCase().split(/\s+/).filter(Boolean);
      found = NEXUS_CATALOG.filter((c) => {
        const hay = `${c.name} ${c.summary} ${c.author} ${c.zh}`.toLowerCase();
        return tokens.every((t) => hay.includes(t));
      });
    }
    const sort = p.sort ?? "endorsements";
    found = [...found].sort((a, b) => (sort === "downloads" ? b.downloads - a.downloads : sort === "updated" ? a.days - b.days : b.endorse - a.endorse));
    const items = found.slice((page - 1) * page_size, page * page_size).map((c) => nexusItem(state, c));
    return { query, is_id_lookup: !!id, total_count: found.length, page, page_size, items };
  },
  get_nexus_mod_bundle: async (p: NexusModIdPayload): Promise<NexusModBundleResponse> => {
    const state = st();
    const id = parseNexusId(p.mod_id);
    const c = id ? catalogFor(state, id) : null;
    if (!c) fail("NOT_FOUND", `N 网上未找到 Mod #${p.mod_id}`);
    await sleep(320);
    const files = bundleFiles(c);
    return {
      mod_info: nexusItem(state, c), files, recommended_file_id: files.find((f) => f.is_recommended)?.file_id ?? null,
      chinese_translations: bundleTranslations(c), nexus_account_mode: state.settings.nexus_account_mode, nxm_registered: state.nxmRegistered,
    };
  },
  install_nexus_bundle: async (p: InstallNexusBundleRequest): Promise<InstallNexusBundleResponse> => {
    const state = st();
    const c = catalogFor(state, p.base_mod_id);
    if (!c) fail("NOT_FOUND", `N 网上未找到 Mod #${p.base_mod_id}`);
    if (!p.target_category.trim()) fail("INVALID_INPUT", "请选择目标中文分类目录");
    const file = bundleFiles(c).find((f) => f.file_id === p.base_file_id);
    if (!file) fail("INVALID_INPUT", "所选本体文件不存在");
    const tr = p.translation_mod_id ? bundleTranslations(c).find((t) => t.mod_id === p.translation_mod_id) ?? null : null;
    if (p.translation_mod_id && !tr) fail("INVALID_INPUT", "所选汉化不在候选列表中");
    const trFileId = p.translation_file_id ?? tr?.recommended_file_id ?? null;
    const existing = state.suites.find((x) => x.nexus_mod_id === c.id);

    const pair = async (suiteKey: string): Promise<boolean> => {
      if (!p.auto_save_pairing || !tr) return false;
      await handlers.save_pairing({
        suite_key: suiteKey, translation_kind: (p.translation_kind === "standalone_mod" ? "standalone_mod" : "nexus_overlay"), source_type: "nexus",
        source_id: tr.mod_id, translation_name: p.translation_name || tr.name, translation_url: tr.url, installed_version: tr.version, notes: "由「搜索与发现」联动安装自动配对",
      } as never);
      return true;
    };

    if (state.settings.nexus_account_mode !== "premium") {
      // 免费账号：N 网不允许 API 直链下载 → 打开官方文件页，由 nxm:// 接管
      const urls = [file.direct_file_url, ...(tr && trFileId ? [directFileUrl(tr.mod_id, trFileId)] : [])];
      const pairing_saved = existing ? await pair(existing.suite_key) : false;
      await sleep(120);
      return {
        mode: "free_nxm_guided",
        message: `当前为 Nexus 免费账号：已记住目标分类「${p.target_category}」，将打开 ${urls.length} 个官方文件页；点 Slow Download 后由 nxm:// 自动拉入暂存台${state.nxmRegistered ? "" : "（尚未注册 nxm:// 协议）"}`,
        staged_items: [], install_report: null, pairing_saved, nxm_urls_to_open: urls,
      };
    }

    guardGame();
    const job = newId("dl");
    const total = tr ? 2 : 1;
    emit("download_progress", 0, total, `Nexus Premium 直链下载：${c.name}`, job);
    await sleep(320);
    const slug = c.name.replace(/[^\w .&'-]/g, "").trim();
    const baseItem = mkStage({
      filename: `${slug}-${c.id}-${(file.version ?? "1.0.0").replace(/\./g, "-")}.zip`, source_path: `${DATA_DIR}\\staging\\nexus\\${file.file_id}.zip`,
      size_bytes: (file.size_kb ?? 1000) * 1024, role: existing ? "base_update" : "new_mod",
      matched_suite_key: existing?.suite_key ?? null, matched_suite_name: existing?.display_name ?? null,
      target_category: existing?.category ?? p.target_category, detected_version: file.version,
      manifests_found: existing ? existing.components.map((x) => x.unique_id) : [`${c.author.replace(/\W/g, "")}.${c.name.replace(/\W/g, "")}`],
      zh_files_found: [], nested_flattened: hash(c.id) % 2 === 0, direct_cn_warning: false,
      target_dirs: existing ? existing.components.map((x) => x.rel_path) : [`${p.target_category}/${slug}`], status: "ready", conflict_note: null,
    });
    const staged = [baseItem];
    if (tr) {
      emit("download_progress", 1, total, `下载适配汉化：${tr.name}`, job);
      await sleep(240);
      staged.push(mkStage({
        filename: tr.recommended_file_name ?? `${tr.name}.zip`, source_path: `${DATA_DIR}\\staging\\nexus\\${trFileId}.zip`, size_bytes: 400_000 + (hash(tr.mod_id) % 3_000_000),
        role: p.translation_kind === "standalone_mod" ? "standalone_translation" : "overlay_translation",
        matched_suite_key: existing?.suite_key ?? null, matched_suite_name: existing?.display_name ?? c.name, target_category: existing?.category ?? p.target_category,
        detected_version: tr.version, manifests_found: [], zh_files_found: ["i18n/zh.json"], nested_flattened: false, direct_cn_warning: false,
        target_dirs: existing ? existing.components.map((x) => x.rel_path) : [`${p.target_category}/${slug}`], status: "ready", conflict_note: null,
      }));
    }
    state.staging.push(...staged);
    reorderStaging(state);
    emit("download_progress", total, total, `已下载 ${staged.length} 个归档到暂存台`, job);

    let install_report: InstallJobReport | null = null;
    let suiteKey = existing?.suite_key ?? null;
    if (p.auto_install) {
      // 汉化包需挂到本体：本体为新 Mod 时先装本体，再把汉化匹配到新 Suite
      install_report = (await handlers.apply_staging({ stage_ids: [baseItem.stage_id], dry_run: false, allow_direct_cn_overwrite: false, i18n_strategy: p.i18n_strategy ?? state.settings.default_i18n_strategy } as never)) as InstallJobReport;
      if (!existing) {
        const ns = [...state.suites].reverse().find((x) => x.category === p.target_category && x.display_name.startsWith(slug.split(" ")[0]));
        if (ns) {
          ns.nexus_mod_id = c.id;
          ns.display_name = c.name;
          suiteKey = ns.suite_key;
        }
      }
      if (staged[1]) {
        const ti = staged[1];
        if (suiteKey) {
          const ss = state.suites.find((x) => x.suite_key === suiteKey)!;
          ti.matched_suite_key = ss.suite_key;
          ti.matched_suite_name = ss.display_name;
          ti.target_dirs = ss.components.map((x) => x.rel_path);
        }
        const r2 = (await handlers.apply_staging({ stage_ids: [ti.stage_id], dry_run: false, allow_direct_cn_overwrite: false, i18n_strategy: p.i18n_strategy ?? state.settings.default_i18n_strategy } as never)) as InstallJobReport;
        install_report = {
          ...install_report, installed_count: install_report.installed_count + r2.installed_count, blocked_count: install_report.blocked_count + r2.blocked_count,
          error_count: install_report.error_count + r2.error_count, results: [...install_report.results, ...r2.results],
        };
      }
      refreshAll(state);
    }
    const pairing_saved = suiteKey ? await pair(suiteKey) : false;
    const ok = install_report ? install_report.installed_count : 0;
    return {
      mode: "premium_auto",
      message: p.auto_install
        ? `已下载并解压安装 ${ok} 个归档到「${existing?.category ?? p.target_category}」${pairing_saved ? "，并写入双轨汉化配对" : ""}`
        : `已下载 ${staged.length} 个归档到暂存台，等待手动确认安装`,
      staged_items: clone(staged), install_report, pairing_saved, nxm_urls_to_open: [],
    };
  },

  // F
  // M. V1.2 批量简介同步 / 中文简介翻译 / 更新日志
  sync_suite_summaries: async (p: SyncSummariesRequest): Promise<SyncSummariesResult> => {
    const state = st();
    const targets = state.suites.filter((s) => s.nexus_mod_id && (!p.suite_keys?.length || p.suite_keys.includes(s.suite_key)));
    const job_id = newId("summary");
    let fetched = 0;
    let skipped = 0;
    let failed = 0;
    for (let i = 0; i < targets.length; i++) {
      const s = targets[i];
      const seedText = GUIDE_SEEDS[s.primary_unique_id]?.nexus ?? null;
      const cached = state.nexusSummaries.has(s.suite_key) || !!seedText;
      if (cached && !p.force) skipped++;
      else if (hash(s.suite_key) % 29 === 0) failed++;
      else {
        state.nexusSummaries.set(s.suite_key, seedText ?? englishNexusSummary(s));
        fetched++;
      }
      if (p.include_thumbnails && !s.thumbnail_url && hash(s.suite_key) % 29 !== 0) s.thumbnail_url = sceneSvg(s.suite_key);
      if (i % 40 === 0) {
        emit("download_progress", i, targets.length, "批量拉取 Nexus 简介与封面（GraphQL v2）…", job_id);
        await sleep(60);
      }
    }
    emit("download_progress", targets.length, targets.length, `简介同步完成：新增 ${fetched} 条，跳过已缓存 ${skipped} 条`, job_id);
    refreshAll(state);
    return { job_id, total_targets: targets.length, fetched_count: fetched, skipped_cached: skipped, failed };
  },
  translate_suite_summaries: async (p: TranslateSummariesRequest): Promise<TranslateSummariesResult> => {
    const state = st();
    const engine = resolveEngine(state, p.engine);
    const scope = state.suites.filter((s) => !p.suite_keys?.length || p.suite_keys.includes(s.suite_key));
    const job_id = newId("tr");
    let skippedCn = 0;
    const pending: ModSuite[] = [];
    for (const s of scope) {
      const src = state.summaryZhSource.get(s.suite_key);
      if (src === "manifest_cn" || (s.summary_zh && !p.force)) skippedCn++;
      else pending.push(s);
    }
    const limit = p.limit && p.limit > 0 ? p.limit : pending.length;
    const batch = pending.slice(0, limit);
    const errors: string[] = [];
    let translated = 0;
    const started = Date.now();
    for (let i = 0; i < batch.length; i++) {
      const s = batch[i];
      if (engine === "mymemory" && hash(s.suite_key) % 31 === 0) {
        errors.push(`${s.display_name}：MyMemory 返回 429（免费额度限流），稍后重试`);
      } else {
        s.summary_zh = mockTranslateSummary(s.display_name, s.category);
        state.summaryZhSource.set(s.suite_key, "translated");
        translated++;
      }
      if (i % 10 === 0) {
        emit("translate_progress", i, batch.length, `批量汉化 Mod 简介（${ENGINE_NAME[engine]}）…`, job_id);
        await sleep(engine === "mymemory" ? 45 : 25);
      }
    }
    if (batch.length === 1) await sleep(engine === "ollama" ? 600 : 360);
    emit("translate_progress", batch.length, batch.length, `简介汉化完成：${translated} 条`, job_id);
    if (translated > 0)
      recordJob({ job_type: "translate", summary: `批量汉化 Mod 中文简介 ${translated} 条（${ENGINE_NAME[engine]}）`, affected_count: translated, can_rollback: false, duration_ms: Date.now() - started });
    return {
      job_id, engine_used: engineUsedLabel(state, engine), translated_count: translated, skipped_already_cn: skippedCn,
      remaining_untranslated: pending.length - translated, failed: errors.length, errors,
    };
  },
  save_suite_summary_zh: async (p: SaveSuiteSummaryZhRequest): Promise<SimpleOk> => {
    const state = st();
    const s = findSuite(p.suite_key);
    const text = p.summary_zh.trim();
    if (text.length > 600) fail("INVALID_INPUT", "中文简介最多 600 字");
    await sleep(60);
    if (text) {
      s.summary_zh = text;
      state.summaryZhSource.set(s.suite_key, "user");
    } else {
      s.summary_zh = null;
      state.summaryZhSource.delete(s.suite_key);
    }
    return { ok: true, message: text ? `已保存「${s.display_name}」的中文简介` : "已清空中文简介" };
  },
  fetch_suite_changelog: async (p: FetchChangelogRequest): Promise<SuiteChangelogResponse> => {
    const state = st();
    const s = findSuite(p.suite_key);
    let c = state.changelogs.get(s.suite_key);
    if (!c || p.force_refresh) {
      if (!changelogSource(s)) fail("NOT_FOUND", "该 Mod 没有 Nexus / GitHub 更新源，无法拉取更新内容");
      await sleep(380);
      c = buildChangelog(s);
      state.changelogs.set(s.suite_key, c);
    }
    return changelogResponse(s, c);
  },
  translate_suite_changelog: async (p: TranslateChangelogRequest): Promise<SuiteChangelogResponse> => {
    const state = st();
    const s = findSuite(p.suite_key);
    let c = state.changelogs.get(s.suite_key);
    if (!c) {
      c = buildChangelog(s);
      state.changelogs.set(s.suite_key, c);
    }
    if (c.entries.length > 0 && (!c.zh || p.force)) {
      resolveEngine(state, p.engine);
      await sleep(520);
      c.zh = translateChangelogEntries(c.entries);
    }
    return changelogResponse(s, c);
  },

  get_settings: (): SettingsPublic => clone(st().settings),
  update_settings: async (p: UpdateSettingsRequest): Promise<SettingsPublic> => {
    const s = st().settings;
    const str = <K extends keyof SettingsPublic>(k: K, v: SettingsPublic[K] | null | undefined) => {
      if (v !== null && v !== undefined) s[k] = v;
    };
    str("game_dir", p.game_dir);
    str("mods_dir", p.mods_dir);
    str("saves_dir", p.saves_dir);
    str("downloads_dir", p.downloads_dir);
    str("watch_downloads", p.watch_downloads);
    str("seven_zip_path", p.seven_zip_path);
    str("llm_base_url", p.llm_base_url);
    str("llm_model", p.llm_model);
    str("ollama_base_url", p.ollama_base_url);
    str("ollama_model", p.ollama_model);
    str("default_i18n_strategy", p.default_i18n_strategy);
    str("preserve_config_json", p.preserve_config_json);
    str("auto_backup_save_on_launch", p.auto_backup_save_on_launch);
    str("launch_args", p.launch_args);
    str("default_new_mod_category", p.default_new_mod_category);
    str("auto_install_nxm_ready", p.auto_install_nxm_ready);
    str("auto_check_app_update", p.auto_check_app_update);
    if (p.nexus_api_key !== null && p.nexus_api_key !== undefined) {
      if (p.nexus_api_key === "") {
        s.has_nexus_api_key = false;
        s.nexus_account_mode = "free";
      } else {
        await sleep(300);
        if (p.nexus_api_key.length < 8) fail("NEXUS_DENIED", "Nexus API Key 校验失败（401），请确认复制完整");
        s.has_nexus_api_key = true;
        s.nexus_account_mode = /prem/i.test(p.nexus_api_key) ? "premium" : "free";
      }
    }
    if (p.github_token !== null && p.github_token !== undefined) s.has_github_token = p.github_token !== "";
    if (p.llm_api_key !== null && p.llm_api_key !== undefined) s.has_llm_api_key = p.llm_api_key !== "";
    return clone(s);
  },

  // N. V1.3 SMAPI 官方兼容状态 · 缺前置一键装 · 日志分享
  translate_compat_summaries: async (p: TranslateCompatRequest): Promise<TranslateCompatResult> => {
    const state = st();
    const engine = resolveEngine(state, p.engine);
    const targets = p.suite_keys?.length ? state.suites.filter((s) => p.suite_keys!.includes(s.suite_key)) : state.suites;
    await sleep(260);
    const r = translateCompat(targets, !!p.force);
    refreshAll(state);
    return { engine_used: engine, translated_count: r.translated, cached_count: r.cached, failed: 0, errors: [] };
  },
  resolve_missing_deps: async (): Promise<MissingDepsResponse> => {
    const state = st();
    await sleep(220);
    return resolveMissing(buildGraph(state), state.suites, state.settings.nexus_account_mode, state.nxmRegistered);
  },
  install_missing_deps: async (p: InstallMissingDepsRequest): Promise<InstallMissingDepsResponse> => {
    const state = st();
    if (!p.items.length) fail("INVALID_INPUT", "没有要安装的前置");
    if (!p.target_category.trim()) fail("INVALID_INPUT", "请选择目标中文分类目录");
    const premium = state.settings.nexus_account_mode === "premium";
    const resolved = resolveMissing(buildGraph(state), state.suites, state.settings.nexus_account_mode, state.nxmRegistered).items;
    const results: MissingDepInstallResult[] = [];
    const staged: { idx: number; stage: StagingItem; existing: ModSuite | undefined; name: string; nexus: string | null }[] = [];
    if (premium || p.items.some((t) => t.github_repo && !t.file_id)) guardGame();
    for (const t of p.items) {
      const item = resolved.find((x) => x.key === t.key);
      const base = { key: t.key, name: t.name, url: null as string | null };
      if (t.nexus_mod_id && t.file_id && !premium) {
        results.push({ ...base, status: "open_page", message: "免费账号需要在 N 网文件页点「Mod Manager Download」，下载好会自动装进所选分类", url: `https://www.nexusmods.com/stardewvalley/mods/${t.nexus_mod_id}?tab=files&file_id=${t.file_id}` });
        continue;
      }
      if (!item || !(t.file_id || t.github_repo)) {
        results.push({ ...base, status: "failed", message: "没有可用的下载地址" });
        continue;
      }
      emit("download_progress", results.length, p.items.length, `下载前置：${t.name}`, null);
      await sleep(200);
      const existing = item.installed_suite_key ? state.suites.find((x) => x.suite_key === item.installed_suite_key) : undefined;
      const stage = mkStage({
        filename: `${t.name.replace(/[^\w .&'-]/g, "")}-${t.nexus_mod_id ?? "gh"}-${(item.latest_version ?? "1.0.0").replace(/\./g, "-")}.zip`,
        source_path: `${DATA_DIR}\\staging\\nexus\\${t.file_id ?? 0}.zip`, size_bytes: 400_000, role: existing ? "base_update" : "new_mod",
        matched_suite_key: existing?.suite_key ?? null, matched_suite_name: existing?.display_name ?? null, target_category: existing?.category ?? p.target_category,
        detected_version: item.latest_version, manifests_found: [item.unique_id ?? `Nexus.${t.nexus_mod_id}`], zh_files_found: [], nested_flattened: false,
        direct_cn_warning: false, target_dirs: existing ? existing.components.map((c) => c.rel_path) : [`${p.target_category}/${t.name}`], status: "ready", conflict_note: null,
      });
      state.staging.push(stage);
      reorderStaging(state);
      staged.push({ idx: results.length, stage, existing, name: t.name, nexus: t.nexus_mod_id });
      results.push({ ...base, status: "installed", message: "已下载并装好" });
    }
    // M8：这一批前置装成一个事务
    let jobIds: string[] = [];
    if (staged.length) {
      const before = state.suites.length;
      const rep = (await handlers.apply_staging({ stage_ids: staged.map((x) => x.stage.stage_id), dry_run: false, allow_direct_cn_overwrite: false, i18n_strategy: state.settings.default_i18n_strategy } as never)) as InstallJobReport;
      jobIds = [rep.job_id];
      let k = before;
      for (const x of staged) {
        const r = rep.results.find((y) => y.stage_id === x.stage.stage_id);
        const ok = r?.status === "installed";
        if (!ok) results[x.idx] = { ...results[x.idx], status: "failed", message: r?.message ?? "安装没有完成" };
        if (ok && !x.existing && state.suites[k]) {
          const ns = state.suites[k++];
          ns.display_name = x.name;
          ns.nexus_mod_id = x.nexus;
          ns.components[0].name = x.name;
        }
      }
      refreshAll(state);
    }
    emit("download_progress", p.items.length, p.items.length, "前置处理完成", null);
    const pages = results.filter((r) => r.status === "open_page");
    const installed = results.filter((r) => r.status === "installed").length;
    return {
      mode: pages.length === 0 ? "premium_auto" : installed === 0 ? "free_nxm_guided" : "mixed",
      installed_count: installed, failed_count: results.filter((r) => r.status === "failed").length, results, pages_to_open: pages,
      job_ids: jobIds, job_id: jobIds.length === 1 ? jobIds[0] : null,
    };
  },
  upload_smapi_log: async (p: UploadSmapiLogRequest): Promise<UploadSmapiLogResponse> => {
    if (!p.confirmed) fail("INVALID_INPUT", "上传日志需要先确认");
    await sleep(600);
    return {
      url: `https://smapi.io/log/${newId("mock").replace(/\W/g, "")}`,
      redacted: p.redact_username ?? true,
      size_bytes: 1_284_330,
      retention_note: "smapi.io 隐私说明：日志以混淆形式保存约 30 天（访问时可续期），拿到链接的人都能查看。",
    };
  },
  // N. 更新流修复、合集配对标记、词条措辞采用与批量一键更新
  apply_updates_batch: async (p: ApplyUpdatesBatchRequest): Promise<ApplyUpdatesBatchResponse> => {
    const state = st();
    const queue = (await handlers.get_update_queue({} as never)) as UpdateQueueResponse;
    const batch_id = newId("batch");
    const pending_items: PendingReviewSummary[] = [];
    const pending_stages: StagingItem[] = [];
    const errors: string[] = [];
    const staged: StagingItem[] = [];
    const premium = state.settings.nexus_account_mode === "premium";
    const activeItems = queue.items.filter((i) => !i.deferred_until_translation && (!p.suite_keys?.length || p.suite_keys.includes(i.suite_key)));
    const ghSuites = activeItems.filter((i) => i.auto_download_via === "github").map((i) => i.suite_key);
    if (ghSuites.length) {
      const dl = (await handlers.download_auto_github({ suite_keys: ghSuites, auto_stage: true } as never)) as DownloadBatchResult;
      staged.push(...dl.staged_items);
    }
    const nxTargets: { nexus_mod_id: string; file_id: number; role: "base" | "translation"; suite_key: string }[] = [];
    for (const item of activeItems) {
      if (item.auto_download_via === "nexus_premium" && item.nexus_mod_id && item.base_file_id) {
        nxTargets.push({ nexus_mod_id: item.nexus_mod_id, file_id: item.base_file_id, role: "base", suite_key: item.suite_key });
      } else if (item.auto_download_via === "nxm_manual") {
        pending_items.push({ stage_id: null, suite_key: item.suite_key, display_name: item.display_name, reason_code: "free_account_manual", reason: "N 网免费账号请打开网页点击 Mod Manager Download", url: item.base_direct_file_url ?? item.base_url });
      }
      for (const t of item.translation_links) {
        if (!t.has_update) continue;
        if (t.needs_manual_file_selection) {
          pending_items.push({ stage_id: null, suite_key: item.suite_key, display_name: `${item.display_name}（${t.name}）`, reason_code: "manual_file_selection", reason: t.manual_selection_reason ?? "需手动打开 N 网选文件", url: t.url });
        } else if (t.source_type === "nexus" && t.file_id && premium) {
          nxTargets.push({ nexus_mod_id: t.source_id, file_id: t.file_id, role: "translation", suite_key: item.suite_key });
        } else if (t.source_type === "nexus" && !premium) {
          pending_items.push({ stage_id: null, suite_key: item.suite_key, display_name: `${item.display_name}（${t.name}）`, reason_code: "free_account_manual", reason: "N 网免费账号请手动下载汉化", url: t.direct_file_url ?? t.url });
        }
      }
    }
    if (nxTargets.length && premium) {
      const dl = (await handlers.download_nexus_premium({ items: nxTargets } as never)) as DownloadBatchResult;
      staged.push(...dl.staged_items);
    }
    let install_job_id: string | null = null;
    let install_report: InstallJobReport | null = null;
    let auto_installed_count = 0;
    const gameRunning = state.gameRunning;
    if (gameRunning || p.download_only) {
      pending_stages.push(...staged);
      if (gameRunning) {
        for (const it of staged) {
          pending_items.push({ stage_id: it.stage_id, suite_key: it.matched_suite_key, display_name: it.matched_suite_name ?? it.filename, reason_code: "game_running", reason: "游戏正在运行，仅下载至待安装", url: null });
        }
      }
    } else {
      const readyIds: string[] = [];
      for (const it of staged) {
        if (it.direct_cn_warning) {
          pending_stages.push(it);
          pending_items.push({ stage_id: it.stage_id, suite_key: it.matched_suite_key, display_name: it.matched_suite_name ?? it.filename, reason_code: "direct_cn_warning", reason: "含直改中文风险，已留待确认", url: null });
        } else if (it.status !== "ready" || it.sub_targets?.some((x) => x.match_status === "skipped_other_pairing" || x.match_status === "ambiguous")) {
          pending_stages.push(it);
          pending_items.push({ stage_id: it.stage_id, suite_key: it.matched_suite_key, display_name: it.matched_suite_name ?? it.filename, reason_code: "needs_review", reason: it.conflict_note ?? "需要人工确认", url: null });
        } else {
          readyIds.push(it.stage_id);
        }
      }
      if (readyIds.length) {
        install_report = (await handlers.apply_staging({ stage_ids: readyIds, dry_run: false, allow_direct_cn_overwrite: false, i18n_strategy: p.i18n_strategy ?? state.settings.default_i18n_strategy } as never)) as InstallJobReport;
        install_job_id = install_report.job_id;
        auto_installed_count = install_report.installed_count;
      }
    }
    refreshAll(state);
    const ov = overview();
    const summary = gameRunning
      ? `检测到星露谷正在运行，仅下载不安装：已下载 ${staged.length} 个更新到待安装`
      : auto_installed_count > 0
        ? `已自动更新 ${auto_installed_count} 项${pending_items.length ? `，另有 ${pending_items.length} 项需要你确认` : ""}`
        : pending_items.length > 0
          ? `有 ${pending_items.length} 项需要你确认或手动处理`
          : "所有未暂缓的模组都已是最新";
    return {
      batch_id, summary, game_running_download_only: gameRunning, downloaded_count: staged.length, skipped_already_installed: 0,
      download_failed_count: 0, auto_installed_count, install_job_id, install_report, pending_items, pending_stages: clone(pending_stages), errors, overview: ov,
    };
  },
  mark_staging_pairings_up_to_date: (p: MarkStagingPairingsRequest): MarkStagingPairingsResult => {
    const state = st();
    const it = state.staging.find((x) => x.stage_id === p.stage_id);
    if (!it) fail("NOT_FOUND", "暂存项不存在");
    const keys = new Set<string>(it.linked_suite_keys ?? []);
    if (it.matched_suite_key) keys.add(it.matched_suite_key);
    for (const sub of it.sub_targets ?? []) if (sub.matched_suite_key) keys.add(sub.matched_suite_key);
    const updated: string[] = [];
    for (const tp of state.pairings) {
      if (keys.has(tp.suite_key)) {
        tp.installed_version = tp.latest_version ?? tp.installed_version;
        tp.installed_file_id = tp.latest_file_id ?? tp.installed_file_id;
        updated.push(tp.suite_key);
      }
    }
    const remove = p.remove_stage ?? true;
    if (remove) state.staging = state.staging.filter((x) => x.stage_id !== p.stage_id);
    else it.status = "installed";
    refreshAll(state);
    return { stage_id: p.stage_id, updated_count: updated.length, updated_suite_keys: updated, removed_stage: remove, message: `已保留现有汉化，并将 ${updated.length} 个关联配对标为最新` };
  },
  adopt_i18n_wording: (p: AdoptI18nWordingRequest): AdoptI18nWordingResult => {
    guardGame();
    const state = st();
    const entries = p.entries?.length
      ? p.entries
      : (p.job_id ? state.wordingDiffsByJob.get(p.job_id) ?? [] : [])
          .filter((d) => (!p.unique_id || d.unique_id === p.unique_id) && (!p.keys?.length || p.keys.includes(d.key)))
          .map((d) => ({ unique_id: d.unique_id, file: d.file, key: d.key, new_zh: d.new_zh }));
    if (entries.length === 0) fail("INVALID_INPUT", "没有可采用的新版措辞词条");
    const files = new Set<string>();
    for (const e of entries) {
      files.add(`${e.unique_id}/${e.file}`);
      for (const s of state.suites) {
        const comp = s.components.find((c) => c.unique_id === e.unique_id);
        if (!comp) continue;
        const store = state.i18n.get(comp.unique_id + "@" + i18nKeyPath(comp));
        const row = store?.entries.find((x) => x.key === e.key);
        if (row) {
          row.zh_value = e.new_zh;
          row.status = "translated";
        }
      }
    }
    refreshAll(state);
    const job_id = recordJob({ job_type: "translate", summary: `采用新版措辞 ${entries.length} 条`, affected_count: entries.length, can_rollback: false, duration_ms: 20 });
    return { job_id, adopted_count: entries.length, affected_files: [...files], message: `已采用新版措辞 ${entries.length} 条` };
  },
  mark_queue_download_waiting: (p: QueueDownloadTrackRequest): SimpleOk => {
    const state = st();
    const key = p.source_type === "nexus"
      ? (p.file_id ? `nexus:${p.source_id}:${p.file_id}` : `nexus:${p.source_id}:manual`)
      : `${p.source_type}:${p.source_id}:manual`;
    const next = p.status ?? "waiting_browser";
    if (next === "idle") state.queueDownloadStates.delete(key);
    else state.queueDownloadStates.set(key, next);
    return { ok: true };
  },
  // P. V1.3 NPC 图鉴与美化改动透视
  list_npcs: (): NpcListResponse => {
    const state = st();
    return mockListNpcs(state.suites, state.assets);
  },
  get_npc_detail: (p: NpcDetailRequest): NpcDetailResponse => {
    const state = st();
    const detail = mockGetNpcDetail(state.suites, state.assets, p);
    if (!detail) fail("NOT_FOUND", `未找到 NPC：${p.npc_id}`);
    return detail;
  },
  // Q. NPC 外观选择（内置 SMAPI 模组联动）
  get_npc_look_status: (): NpcLookStatus => {
    refreshLookAvailability(st());
    return mockGetNpcLookStatus(st().npcLook);
  },
  install_npc_look_mod: (): NpcLookModActionResult => {
    guardGame();
    const state = st();
    const look = state.npcLook;
    if (mockSaveGuard.builtinParentDisabled) {
      fail("INVALID_INPUT", "内置模组的外层文件夹「[0]管家自带」被停用了，请先启用外层文件夹，或将内置模组移到 Mods 根目录。");
    }
    const prev = { installed: look.installed, enabled: look.enabled, ver: look.installedVersion };
    let action: NpcLookModActionResult["action"] = "already_ready";
    const missing = mockSaveGuard.notReady === "dll_missing";
    if (missing && prev.ver && cmpVer(prev.ver, look.bundledVersion) > 0) {
      fail("INVALID_INPUT", "内置模组版本比管家内嵌版本更新，请使用对应版本的管家修复。");
    }
    let message = `内置模组已是最新启用态（v${look.bundledVersion}），已刷新外观列表`;
    let job_id: string | null = null;
    if (!look.installed) {
      look.installed = true;
      look.enabled = true;
      look.installedVersion = look.bundledVersion;
      action = "installed";
      message = `已安装内置模组「模组管家·换装与存档保护」v${look.bundledVersion}`;
      job_id = recordJob(
        { job_type: "install", summary: message, affected_count: 1, can_rollback: true, duration_ms: 45 },
        () => {
          look.installed = prev.installed;
          look.enabled = prev.enabled;
          look.installedVersion = prev.ver;
        },
      );
    } else if (look.enabled && prev.ver !== look.bundledVersion) {
      look.installedVersion = look.bundledVersion;
      action = "updated";
      message = `已将内置模组从 v${prev.ver} 更新到 v${look.bundledVersion}（已保留配置、外观选择与缓存）`;
      job_id = recordJob(
        { job_type: "install", summary: message, affected_count: 1, can_rollback: true, duration_ms: 40 },
        () => {
          look.installedVersion = prev.ver;
        },
      );
    } else if (!look.enabled) {
      look.enabled = true;
      look.installedVersion = look.bundledVersion;
      action = prev.ver !== look.bundledVersion ? "updated_and_enabled" : "enabled";
      message = action === "enabled" ? "已启用内置模组「模组管家·换装与存档保护」" : `已启用并更新内置模组至 v${look.bundledVersion}（已保留配置、外观选择与缓存）`;
      job_id = recordJob(
        { job_type: "toggle", summary: message, affected_count: 1, can_rollback: true, duration_ms: 18 },
        () => {
          look.enabled = prev.enabled;
          look.installedVersion = prev.ver;
        },
      );
    }
    if (missing) {
      mockSaveGuard.notReady = null;
      if (prev.installed && prev.ver === look.bundledVersion) {
        action = prev.enabled ? "repaired" : "repaired_and_enabled";
        message = prev.enabled ? "已补回并校验内置模组 DLL，玩家配置保持不变。" : "已补回并校验内置模组 DLL，已启用，玩家配置保持不变。";
      }
    }
    look.looksGeneratedAt = iso();
    emit("npc_looks_updated", 5, 5, "已更新角色换装列表", job_id, { generated_at: look.looksGeneratedAt });
    return { job_id, action, message, status: mockGetNpcLookStatus(look), cleaned_choices: [] };
  },
  disable_npc_look_mod: (): NpcLookModActionResult => {
    guardGame();
    const state = st();
    const look = state.npcLook;
    if (!look.installed) {
      return {
        job_id: null,
        action: "not_installed",
        message: "尚未安装内置模组「模组管家·换装与存档保护」",
        status: mockGetNpcLookStatus(look),
        cleaned_choices: [],
      };
    }
    if (!look.enabled) {
      return {
        job_id: null,
        action: "already_disabled",
        message: "内置模组已处于停用状态",
        status: mockGetNpcLookStatus(look),
        cleaned_choices: [],
      };
    }
    look.enabled = false;
    const message = "已停用内置模组「模组管家·换装与存档保护」";
    const job_id = recordJob(
      { job_type: "toggle", summary: message, affected_count: 1, can_rollback: true, duration_ms: 16 },
      () => {
        look.enabled = true;
      },
    );
    return { job_id, action: "disabled", message, status: mockGetNpcLookStatus(look), cleaned_choices: [] };
  },
  get_npc_look_summary: (): NpcLookSummaryResponse => {
    refreshLookAvailability(st());
    return mockGetNpcLookSummary(st().npcLook);
  },
  get_npc_look_candidates: (p: NpcDetailRequest): NpcLookCandidatesResponse => {
    refreshLookAvailability(st());
    const res = mockGetNpcLookCandidates(st().npcLook, p.npc_id);
    if (!res) fail("NOT_FOUND", `未找到可切换外观的 NPC：${p.npc_id}`);
    return res;
  },
  set_npc_look_choice: (p: SetNpcLookChoiceRequest): SetNpcLookChoiceResult => {
    const state = st();
    refreshLookAvailability(state);
    const look = state.npcLook;
    if (!look.installed) fail("INVALID_INPUT", "尚未安装内置模组「模组管家·换装与存档保护」");
    const seed = findMockNpcLookSeed(p.npc_id);
    if (!seed) fail("NOT_FOUND", `未找到 NPC：${p.npc_id}`);
    if (!["portrait", "sprite", "both", "hd"].includes(p.kind)) fail("INVALID_INPUT", `无效的外观类型：${p.kind}`);
    const optId = p.option_id && p.option_id.trim() ? p.option_id.trim() : null;
    const cur = look.choices.get(seed.npc_id) ?? { portrait: null, sprite: null, hd: null };
    const previousHdId = mockNormalizeHdId(cur.hd);
    let appliedPortrait = false;
    let appliedSprite = false;
    let appliedHd = false;
    let hdAutoDisabled = false;

    if (p.kind === "hd") {
      // V1.5 P.3：null = 跟随 Portraiture，"vanilla" = 不用高清，其余 = 高清文件夹名
      const hdId = optId && optId.toLowerCase() === "vanilla" ? "vanilla" : optId;
      if (hdId && !mockHdOptionIds(seed.npc_id).includes(hdId)) fail("NOT_FOUND", hdId);
      cur.hd = hdId;
      appliedHd = true;
    } else if (p.kind === "portrait") {
      if (optId && !seed.portrait_options.some((o) => o.id === optId)) fail("NOT_FOUND", `立绘候选不存在：${optId}`);
      cur.portrait = optId;
      appliedPortrait = true;
    } else if (p.kind === "sprite") {
      if (optId && !seed.sprite_options.some((o) => o.id === optId)) fail("NOT_FOUND", `行走图候选不存在：${optId}`);
      cur.sprite = optId;
      appliedSprite = true;
    } else {
      if (optId) {
        const hasP = seed.portrait_options.some((o) => o.id === optId);
        const hasS = seed.sprite_options.some((o) => o.id === optId);
        if (!hasP && !hasS) fail("NOT_FOUND", `候选套不存在：${optId}`);
        cur.portrait = hasP ? optId : null;
        cur.sprite = hasS ? optId : null;
        appliedPortrait = hasP;
        appliedSprite = hasS;
        // V1.6：与游戏内 F6（LookCycleHelper.CycleLinkedSet）保持完全一致
        const hdDecision = mockComputeLinkedSetHd(seed.npc_id, optId, hasP, previousHdId);
        cur.hd = hdDecision.nextHd;
        appliedHd = hdDecision.appliedHd;
        hdAutoDisabled = hdDecision.hdAutoDisabled;
      } else {
        cur.portrait = null;
        cur.sprite = null;
        appliedPortrait = true;
        appliedSprite = true;
        const hdDecision = mockComputeLinkedSetHd(seed.npc_id, null, false, previousHdId);
        cur.hd = hdDecision.nextHd;
        appliedHd = hdDecision.appliedHd;
      }
    }

    if (mockLookChoiceIsDefault(cur)) look.choices.delete(seed.npc_id);
    else look.choices.set(seed.npc_id, cur);

    const optName = optId
      ? (seed.portrait_options.find((o) => o.id === optId)?.name ??
        seed.sprite_options.find((o) => o.id === optId)?.name ??
        optId)
      : "默认";
    const bothSuffix = hdAutoDisabled
      ? "，高清立绘已自动改成不用高清"
      : appliedHd && cur.hd && cur.hd !== "vanilla"
        ? "，同套高清立绘已一并切换"
        : "";
    const message =
      p.kind === "hd"
        ? optId === null
          ? `已将「${seed.display_name}」的高清立绘恢复为跟随 Portraiture`
          : cur.hd === "vanilla"
            ? `已将「${seed.display_name}」设为不用高清立绘（显示所选普通立绘）`
            : `已将「${seed.display_name}」的高清立绘切换为「${mockHdOptionName(seed.npc_id, cur.hd!)}」`
        : p.kind === "both"
          ? optId === null
            ? appliedHd
              ? `已将「${seed.display_name}」的立绘、行走图与高清立绘恢复默认`
              : `已将「${seed.display_name}」的立绘与行走图恢复默认`
            : (appliedPortrait && appliedSprite
                ? `已将「${seed.display_name}」的立绘与行走图切换为「${optName}」`
                : appliedPortrait
                  ? `已将「${seed.display_name}」切换为「${optName}」（仅含立绘，行走图保持默认）`
                  : `已将「${seed.display_name}」切换为「${optName}」（仅含行走图，立绘保持默认）`) + bothSuffix
          : optId === null
            ? `已将「${seed.display_name}」的${p.kind === "portrait" ? "立绘" : "行走图"}恢复默认`
            : `已将「${seed.display_name}」的${p.kind === "portrait" ? "立绘" : "行走图"}切换为「${optName}」`;

    return {
      npc_id: seed.npc_id,
      display_name: seed.display_name,
      kind: p.kind,
      selected_portrait_id: cur.portrait,
      selected_sprite_id: cur.sprite,
      selected_hd_id: cur.hd ?? null,
      applied_portrait: appliedPortrait,
      applied_sprite: appliedSprite,
      applied_hd: appliedHd,
      portraiture_managed: mockPortraitureManaged(seed.npc_id),
      hd_occluding_portrait: !appliedHd && appliedPortrait && !!cur.portrait && mockPortraitureManaged(seed.npc_id) && cur.hd !== "vanilla",
      hd_auto_disabled: hdAutoDisabled,
      previous_hd_id: previousHdId,
      message,
    };
  },
  apply_npc_look_set_to_all: (p: ApplyNpcLookSetToAllRequest): ApplyNpcLookSetToAllResult => {
    const state = st();
    refreshLookAvailability(state);
    const look = state.npcLook;
    if (!look.installed) fail("INVALID_INPUT", "尚未安装内置模组「模组管家·换装与存档保护」，请先安装后再切换外观");
    const kind = p.kind ?? "both";
    if ((kind !== "both" && kind !== "portrait" && kind !== "sprite" && kind !== "hd") || !p.set_id?.trim()) fail("INVALID_INPUT", "参数不对");
    const r = mockApplyLookSetToAll(look, kind === "hd" && p.set_id.trim().toLowerCase() === "vanilla" ? "vanilla" : p.set_id.trim(), kind);
    if (!r.setName) fail("NOT_FOUND", p.set_id);
    const what = kind === "portrait" ? "立绘" : kind === "sprite" ? "行走图" : kind === "hd" ? "高清立绘" : "外观";
    const autoNote = r.hdAutoDisabledCount > 0 ? `；其中 ${r.hdAutoDisabledCount} 位的高清立绘已自动改成不用高清，可在角色详情里改回` : "";
    return {
      set_id: kind === "hd" && p.set_id.trim().toLowerCase() === "vanilla" ? "vanilla" : p.set_id.trim(),
      set_name: r.setName,
      kind,
      applied_count: r.applied.length,
      changed_count: r.changed,
      skipped_count: r.skipped,
      hd_auto_disabled_count: r.hdAutoDisabledCount,
      applied_npc_ids: r.applied,
      message: `已把 ${r.applied.length} 位角色的${what}换成「${r.setName}」${r.skipped ? `，另有 ${r.skipped} 位没有这一套，保持不变` : ""}${autoNote}`,
    };
  },
  /** 仅开发 Mock：把内置模组设成「没装 / 已停用 / 有新版 / 就绪」，供 e2e 与布局回归 */
  mock_npc_look_state: (p: { state: "missing" | "disabled" | "update" | "ready" }) => {
    const look = st().npcLook;
    look.installed = p.state !== "missing";
    look.enabled = p.state !== "missing" && p.state !== "disabled";
    look.installedVersion = p.state === "missing" ? null : p.state === "update" ? "1.0.0" : look.bundledVersion;
    return mockGetNpcLookStatus(look);
  },
  reset_npc_look_choices: (p: ResetNpcLookChoicesRequest): ResetNpcLookChoicesResult => {
    const look = st().npcLook;
    const kind = p.kind ?? "both";
    const filter = p.npc_ids?.length ? new Set(p.npc_ids.map((x) => x.toLowerCase())) : null;
    const resetIds: string[] = [];
    for (const [npcId, entry] of [...look.choices.entries()]) {
      if (filter && !filter.has(npcId.toLowerCase())) continue;
      let touched = false;
      // V1.5 P.3：both（默认）保留 hd；hd 只清高清；all 全清
      if ((kind === "both" || kind === "portrait" || kind === "all") && entry.portrait !== null) {
        entry.portrait = null;
        touched = true;
      }
      if ((kind === "both" || kind === "sprite" || kind === "all") && entry.sprite !== null) {
        entry.sprite = null;
        touched = true;
      }
      if ((kind === "hd" || kind === "all") && (entry.hd ?? null) !== null) {
        entry.hd = null;
        touched = true;
      }
      if (touched) resetIds.push(npcId);
      if (mockLookChoiceIsDefault(entry)) look.choices.delete(npcId);
    }
    return {
      reset_count: resetIds.length,
      reset_npc_ids: resetIds,
      message: resetIds.length ? `已将 ${resetIds.length} 位角色的外观选择重置为默认` : "当前没有需要重置的自定义外观选择",
    };
  },
};

function candidatesFor(s: ModSuite): PairingCandidate[] {
  const h = hash(s.suite_key);
  if (h % 5 === 0) return [];
  const base = Number(s.nexus_mod_id ?? 20000) + 11000 + (h % 900);
  const list: PairingCandidate[] = [
    {
      source_type: "nexus", source_id: String(base), translation_kind: "nexus_overlay", name: `${s.display_name} 简体中文汉化`,
      version: s.installed_version, author: ["星露谷汉化组", "Yuki", "鹈鹕镇翻译社", "SDV-CN"][h % 4], summary: "完整汉化 i18n/zh.json，含对话与物品描述",
      endorsements: 80 + (h % 2400), updated_at: iso(60 * 24 * (h % 50)), url: `https://www.nexusmods.com/stardewvalley/mods/${base}`,
      match_reason: "nexus_search_cn", confidence: 0.92 - (h % 10) / 100,
    },
    {
      source_type: "nexus", source_id: String(base + 7), translation_kind: "standalone_mod", name: `[CP] ${s.display_name} Chinese`,
      version: null, author: "Translator", summary: "Chinese translation (反向依赖命中)", endorsements: h % 300, updated_at: iso(60 * 24 * (40 + (h % 200))),
      url: `https://www.nexusmods.com/stardewvalley/mods/${base + 7}`, match_reason: "reverse_dependency_cn", confidence: 0.71,
    },
  ];
  return h % 3 === 0 ? list.slice(0, 1) : list;
}

// ─────────────────────────── V1.4：批量撤销 · 闪退识别 · 二分排查 ───────────────────────────

let lastExit: GameExitVerdict | null = null;
const bisectHost: BisectHost = {
  suites: () => st().suites,
  setEnabled: (c, on) => setCompEnabled(c, on),
  commit: (n, kind) => {
    const id = recordJob({
      job_type: kind,
      summary: kind === "bisect" ? `闪退排查：切换 ${n} 个组件` : `闪退排查结束：恢复 ${n} 个组件`,
      affected_count: n,
      can_rollback: false,
      duration_ms: 40 + n,
    });
    refreshAll(st());
    return id;
  },
  lastExit: () => lastExit,
  saves: () => st().saves.map((s) => ({ folder_name: s.folder_name, farm_name: s.farm_name })),
  backup: (folder) => {
    const state = st();
    const sv = state.saves.find((s) => s.folder_name === folder)!;
    const rec: SaveBackupRecord = {
      backup_id: newId("bk"), save_folder: sv.folder_name, farm_name: sv.farm_name, label: "闪退排查前自动备份",
      archive_path: `${DATA_DIR}\\save_backups\\${sv.folder_name}\\${Date.now()}.zip`, size_bytes: Math.round(sv.size_bytes * 0.23), created_at: iso(),
    };
    state.backups.unshift(rec);
    return rec.backup_id;
  },
  // Mock：没有真实安装时间，取几个普通模组当作“最近装的”
  recent: () => new Set(st().suites.filter((s) => s.enabled_state === "enabled" && !s.components.some((c) => c.unique_id.toLowerCase().startsWith("smapi."))).slice(3, 12).map((s) => s.suite_key)),
};
Object.assign(handlers, mockBisect(bisectHost), {
  // ── V1.5 ──
  launch_for_save: async (p: LaunchForSaveRequest): Promise<LaunchForSaveResponse> => {
    const state = st();
    const sv = state.saves.find((x) => x.folder_name === p.save_folder);
    if (!sv) fail("NOT_FOUND", `找不到存档：${p.save_folder}`);
    if (!p.dry_run && state.gameRunning) fail("GAME_RUNNING", "游戏已在运行中");
    const active = state.profiles.find((x) => x.id === state.activeProfileId) ?? null;
    const bound = state.profiles.filter((x) => x.bound_save_folder === sv.folder_name);
    const base = {
      save_folder: sv.folder_name, farm_name: sv.farm_name, candidate_profiles: [] as ModProfile[], applied_profile: null as ModProfile | null,
      active_profile: null as ModProfile | null, switch_report: null as ProfileSwitchReport | null, extra_backup_created: null as SaveBackupRecord | null,
      version_change: null as VersionChangeCheck | null, launch_result: null as LaunchGameResult | null,
    };
    const launch = (backupSave: boolean) =>
      handlers.launch_game({
        backup_bound_save: backupSave, save_folder_override: sv.folder_name, extra_args: p.extra_args ?? null,
        acknowledge_version_change: p.acknowledge_version_change, backup_all_saves: p.backup_all_saves,
      } as never) as Promise<LaunchGameResult>;
    if (bound.length === 0) {
      if (state.v15.versionChange && !p.acknowledge_version_change)
        return { ...base, status: "needs_version_confirm", binding_state: "unbound", active_profile: clone(active), version_change: clone(state.v15.versionChange), message: "检测到游戏或 SMAPI 版本变化，请先确认是否继续启动" };
      if (p.dry_run) return { ...base, status: "dry_run", binding_state: "unbound", active_profile: clone(active), message: `存档「${sv.farm_name}」尚未绑定玩法方案，将按当前模组状态直接启动` };
      state.v15.nextLoadedSave = sv.folder_name;
      const r = await launch(p.backup_save ?? state.settings.auto_backup_save_on_launch);
      return { ...base, status: "launched_unbound", binding_state: "unbound", active_profile: clone(active), launch_result: r, message: `存档「${sv.farm_name}」未绑定玩法方案，已按当前模组状态启动游戏` };
    }
    const binding = bound.length > 1 ? "multiple" : "single";
    if (bound.length > 1 && !p.chosen_profile_id)
      return { ...base, status: "choose_profile", binding_state: binding, candidate_profiles: clone(bound), active_profile: clone(active), message: `存档「${sv.farm_name}」绑定了 ${bound.length} 个玩法方案，请选择要用哪一个` };
    let target = bound[0];
    if (p.chosen_profile_id) {
      const chosen = state.profiles.find((x) => x.id === p.chosen_profile_id);
      if (!chosen) fail("NOT_FOUND", "选的玩法方案不存在");
      if (!bound.includes(chosen)) fail("INVALID_INPUT", "选的玩法方案没有绑定这个存档");
      target = chosen;
    }
    const preview = (await handlers.switch_profile({ profile_id: target.id, dry_run: true } as never)) as ProfileSwitchReport;
    const needSwitch = target.id !== state.activeProfileId || preview.enabled_count + preview.disabled_count > 0;
    if (needSwitch && (preview.save_content_risks?.length ?? 0) > 0 && !p.confirm_save_risk)
      return { ...base, status: "needs_save_risk_confirm", binding_state: binding, applied_profile: clone(target), active_profile: clone(active), switch_report: preview, message: "切换玩法方案会停用往存档里加过内容的模组，请先确认风险" };
    if (state.v15.versionChange && !p.acknowledge_version_change)
      return { ...base, status: "needs_version_confirm", binding_state: binding, applied_profile: clone(target), active_profile: clone(active), switch_report: preview, version_change: clone(state.v15.versionChange), message: "检测到游戏或 SMAPI 版本变化，请先确认是否继续启动" };
    if (p.dry_run) return { ...base, status: "dry_run", binding_state: binding, applied_profile: clone(target), active_profile: clone(active), switch_report: preview, message: "预检通过" };
    let extra: SaveBackupRecord | null = null;
    if (p.extra_backup_save_folder) extra = (await handlers.backup_save({ save_folder: p.extra_backup_save_folder, label: "切换方案前备份" } as never)) as SaveBackupRecord;
    const report = needSwitch ? ((await handlers.switch_profile({ profile_id: target.id, dry_run: false } as never)) as ProfileSwitchReport) : preview;
    const r = await launch(true);
    const applied = state.profiles.find((x) => x.id === target.id)!;
    return {
      ...base, status: "launched", binding_state: binding, applied_profile: clone(applied), switch_report: report, extra_backup_created: extra, launch_result: r,
      message: needSwitch ? `已切换到方案「${applied.name}」、备份存档「${sv.farm_name}」并启动游戏` : `已备份存档「${sv.farm_name}」并启动游戏`,
    };
  },
  resolve_save_profile_mismatch: (p: ResolveSaveProfileMismatchRequest): SimpleOk => {
    const state = st();
    const m = state.v15.mismatch;
    if (p.action !== "dismiss" && p.action !== "rebind_to_played") fail("INVALID_INPUT", "不认识的处理方式");
    if (!m) return { ok: true, message: "没有要处理的提醒" };
    if (p.action === "rebind_to_played") {
      if (!m.played_profile_id) fail("INVALID_INPUT", "上次没有选方案，没法改绑定");
      const played = state.profiles.find((x) => x.id === m.played_profile_id);
      if (!played) fail("NOT_FOUND", "上次用的玩法方案已经删掉了");
      for (const x of state.profiles) if (x.bound_save_folder === m.save_folder && x.id !== played.id) x.bound_save_folder = null;
      played.bound_save_folder = m.save_folder;
      played.updated_at = iso();
    }
    state.v15.mismatch = null;
    refreshAll(state);
    return { ok: true, message: p.action === "dismiss" ? "以后不再提醒这一次" : `存档「${m.farm_name}」已改成绑定方案「${m.played_profile_name}」` };
  },
  get_localization_overview: async (): Promise<LocalizationOverviewResponse> => {
    await sleep(80);
    const state = st();
    return buildLocalizationOverview(state.suites, state.pairings.length, state.npcLook.installed ? 3 : 2, hash);
  },
  // ── V1.6 R：进存档时的保护（与真实后端 save_guard.rs get_save_guard_status 口径一致；能力最低 1.2.0，打包 1.2.1） ──
  get_save_guard_status: (): SaveGuardStatusResponse => {
    const state = st();
    const look = mockGetNpcLookStatus(state.npcLook);
    const active = state.profiles.find((x) => x.id === state.activeProfileId) ?? null;
    const bisectActive = mockSaveGuard.bisectOverride ?? mockBisectActive();
    const saveContentSuites = state.suites.filter((s) => s.adds_to_save).slice(0, 6);
    const relPath = look.rel_path ?? "SdvModManager.NpcLook";
    const expectationPath = look.installed ? `${state.settings.mods_dir}\\${relPath}\\save-guard.json` : null;
    const scannedAt = iso(5);
    const supportsSaveGuard =
      look.installed &&
      look.enabled &&
      look.installed_version !== null &&
      cmpVer(look.installed_version, "1.2.0") >= 0;
    const saves: SaveGuardSaveSummary[] = state.saves.map((sv, idx) => {
      const bound = state.profiles.filter((p) => p.bound_save_folder === sv.folder_name);
      const profileMismatch = bound.length > 0 && (!active || !bound.some((b) => b.id === active.id));
      const sampleSuites = idx === 0 ? saveContentSuites : saveContentSuites.slice(0, 3);
      const missingNames = sampleSuites
        .filter((s) => s.enabled_state !== "enabled" || s.parent_disabled)
        .map((s) => s.display_name);
      const missingCount = missingNames.length;
      const statusKind =
        missingCount > 0 && profileMismatch
          ? "both"
          : missingCount > 0
            ? "missing_mods"
            : profileMismatch
              ? "profile_mismatch"
              : "ok";
      const statusZh =
        statusKind === "both"
          ? `当前缺少 ${missingCount} 个存档模组，且激活方案与绑定方案「${bound.map((b) => b.name).join(" / ")}」不一致`
          : statusKind === "missing_mods"
            ? `当前缺少 ${missingCount} 个该存档用到的模组`
            : statusKind === "profile_mismatch"
              ? `当前激活方案与绑定方案「${bound.map((b) => b.name).join(" / ")}」不一致`
              : "模组与方案均就绪";
      if (mockSaveGuard.unscanned) {
        return {
          save_folder: sv.folder_name,
          farm_name: sv.farm_name,
          farmer_name: sv.farmer_name,
          bound_profile_ids: bound.map((b) => b.id),
          bound_profile_names: bound.map((b) => b.name),
          profile_mismatch: profileMismatch,
          used_mod_count: 0,
          missing_mod_count: 0,
          uninstalled_mod_count: 0,
          missing_mod_names: [],
          status_kind: "unscanned",
          status_zh: "尚未扫描该存档",
          last_scanned_at: null,
        };
      }
      return {
        save_folder: sv.folder_name,
        farm_name: sv.farm_name,
        farmer_name: sv.farmer_name,
        bound_profile_ids: bound.map((b) => b.id),
        bound_profile_names: bound.map((b) => b.name),
        profile_mismatch: profileMismatch,
        used_mod_count: sampleSuites.length,
        missing_mod_count: missingCount,
        uninstalled_mod_count: 0,
        missing_mod_names: missingNames.slice(0, 5),
        status_kind: statusKind,
        status_zh: statusZh,
        last_scanned_at: scannedAt,
      };
    });
    // 后端的 guard_ready：支持保护 && DLL 在 && 不在排查 && 开关明确打开 && 清单能读、版本 1/2、不是排查态
    const broken = mockSaveGuard.notReady;
    const dllPresent = look.installed && broken !== "dll_missing";
    const setting = Object.entries(state.configs.get(MOCK_BUILTIN_UID)?.data ?? {}).find(([key]) => key.toLowerCase() === "enablesaveguard")?.[1];
    const configEnabled = setting === undefined ? true : typeof setting === "boolean" ? setting
      : typeof setting === "string" && /^(true|false)$/i.test(setting.trim()) ? setting.trim().toLowerCase() === "true" : null;
    const expectationExists = look.installed && broken !== "manifest_missing";
    const expectationReadable = expectationExists && broken !== "manifest_broken" && broken !== "manifest_corrupt";
    const guardReason: SaveGuardStatusResponse["guard_reason"] =
      !look.installed ? "not_installed" : !look.enabled ? "disabled" : !supportsSaveGuard ? "version_too_low"
      : bisectActive ? "bisect_paused" : !dllPresent ? "dll_missing"
      : configEnabled === false ? "switch_off" : configEnabled === null ? "switch_unknown"
      : !expectationExists ? "manifest_missing" : !expectationReadable ? "manifest_corrupt"
      : broken === "manifest_unsupported" || broken === "manifest_bisect_stale" ? broken : "ready";
    const guardReady = guardReason === "ready";
    // 和后端一样：有没扫描过的存档且游戏没开时，后台静默预扫，扫完推 save_guard_updated
    if (mockSaveGuard.unscanned && !state.gameRunning && !mockSaveGuard.scanning) {
      mockSaveGuard.scanning = true;
      void sleep(mockSaveGuard.scanMs).then(() => {
        mockSaveGuard.scanning = false;
        mockSaveGuard.unscanned = false;
        emit("save_guard_updated", state.saves.length, state.saves.length, `已扫描 ${state.saves.length} 个存档`, null, null);
      });
    }
    const hintZh = !look.installed
      ? "尚未安装管家内置模组「模组管家·换装与存档保护」，安装后即可开启进存档时的缺模组与错方案保护。"
      : !look.enabled
        ? "管家内置模组当前已停用，重新启用后即可恢复进存档保护。"
        : !supportsSaveGuard
          ? `当前内置模组为 v${look.installed_version ?? "?"}，更新至 v${look.bundled_version} 即可开启进存档时的缺模组与错方案保护。`
          : bisectActive
            ? "当前处于闪退排查期间，游戏内进存档保护弹窗已自动暂停，排查结束后恢复。"
            : !dllPresent
              ? "内置模组的程序文件缺失或不可读，请检查并重新安装内置模组。"
              : configEnabled === false
                ? "内置模组已关闭进存档保护，请在模组设置中开启 EnableSaveGuard 后重新启动游戏。"
                : configEnabled === null
                  ? "无法确认内置模组的保护开关，请检查 config.json 的 EnableSaveGuard 设置。"
                  : !expectationExists
                    ? "内置模组已就绪，点击「重新检查全部存档」或启动游戏后将自动生成进存档保护清单。"
                    : !guardReady
                      ? "保护清单损坏、版本不支持或仍处于排查状态，请重新检查全部存档。"
                      : "进存档保护已就绪：读档时会自动核对存档用到的模组与绑定方案。";
    return {
      builtin_installed: look.installed,
      builtin_enabled: look.installed && look.enabled,
      builtin_version: look.installed_version,
      bundled_version: look.bundled_version,
      builtin_supports_save_guard: supportsSaveGuard,
      update_available: look.update_available,
      builtin_rel_path: look.rel_path,
      expectation_file_exists: expectationExists,
      expectation_generated_at: expectationReadable ? scannedAt : null,
      expectation_file_path: expectationPath,
      active_profile_id: active?.id ?? null,
      active_profile_name: active?.name ?? null,
      bisect_active: bisectActive,
      guard_ready: guardReady,
      guard_reason: guardReason,
      builtin_suite_key: look.installed ? MOCK_BUILTIN_KEY : null,
      hint_zh: hintZh,
      saves,
    };
  },
  inspect_save_mods: (p: InspectSaveModsRequest): SaveModsDetailResponse => {
    const state = st();
    if (!p.save_folder || /[\\/]/.test(p.save_folder) || p.save_folder.includes("..")) {
      fail("PATH_TRAVERSAL", "禁止越界路径、设备名或链接");
    }
    const sv = state.saves.find((x) => x.folder_name === p.save_folder);
    if (!sv) fail("NOT_FOUND", `找不到存档：${p.save_folder}`);
    const active = state.profiles.find((x) => x.id === state.activeProfileId) ?? null;
    const bound = state.profiles.filter((pr) => pr.bound_save_folder === sv.folder_name);
    const profileMismatch = bound.length > 0 && (!active || !bound.some((b) => b.id === active.id));
    const sampleSuites = state.suites.filter((s) => s.adds_to_save).slice(0, 6);
    const usedMods: SaveUsedModItem[] = sampleSuites.map((s) => {
      const enabled = s.enabled_state === "enabled" && !s.parent_disabled;
      return {
        suite_key: s.suite_key,
        display_name: s.display_name,
        category: s.category,
        required_unique_ids: s.components.map((c) => c.unique_id),
        installed: true,
        currently_enabled: enabled,
        parent_disabled: Boolean(s.parent_disabled),
        source: "save_scan",
        save_content: clone(s.save_content ?? []),
        save_evidence_zh: (s.save_content ?? []).map((e) => e.summary_zh).join("；") || "存档中检测到该模组实体 ID",
        consequence_zh: "缺少该模组时，存档里的自定义物品、建筑、角色或地图内容在睡觉存档后可能永久丢失",
      };
    });
    usedMods.sort((a, b) => {
      const rank = (m: SaveUsedModItem) => (!m.installed ? 0 : !m.currently_enabled ? 1 : 2);
      return rank(a) - rank(b) || a.display_name.toLowerCase().localeCompare(b.display_name.toLowerCase());
    });
    const missingCount = usedMods.filter((m) => !m.currently_enabled).length;
    return {
      save_folder: sv.folder_name,
      farm_name: sv.farm_name,
      farmer_name: sv.farmer_name,
      save_size_bytes: sv.size_bytes,
      bound_profile_ids: bound.map((b) => b.id),
      bound_profile_names: bound.map((b) => b.name),
      active_profile_id: active?.id ?? null,
      active_profile_name: active?.name ?? null,
      profile_mismatch: profileMismatch,
      from_cache: !p.force_rescan,
      scan_duration_ms: p.force_rescan ? 48 : 1,
      scanned_at: iso(),
      missing_mod_count: missingCount,
      uninstalled_mod_count: 0,
      used_mods: usedMods,
    };
  },
  sync_save_guard: (p: SyncSaveGuardRequest): SyncSaveGuardResult => {
    const state = st();
    const look = mockGetNpcLookStatus(state.npcLook);
    const relPath = look.rel_path ?? "SdvModManager.NpcLook";
    const total = state.saves.length;
    const rescanned = p?.force_rescan ? total : 0;
    const generatedAt = iso();
    // 和后端一样：游戏运行期间不写盘，只记下待写，游戏退出后统一同步（deferred 不是失败）
    if (state.gameRunning || mockSaveGuard.forceDeferred) {
      return {
        synced: false,
        wrote_file: false,
        deferred: true,
        expectation_file_path: look.installed ? `${state.settings.mods_dir}\\${relPath}\\save-guard.json` : null,
        generated_at: generatedAt,
        total_saves: total,
        rescanned_saves: 0,
        cached_saves: 0,
        scan_duration_ms: 0,
        message: "游戏正在运行，进存档保护清单会在游戏退出后自动同步",
      };
    }
    const message = !look.installed
      ? `已扫描 ${total} 个存档，但尚未安装内置模组`
      : rescanned > 0
        ? `已扫描 ${rescanned} 个存档并更新进存档保护清单`
        : `已同步 ${total} 个存档的进存档保护清单（全部命中缓存）`;
    // 和后端一样：同步会重写 save-guard.json，没生成 / 坏掉的清单就好了
    if (look.installed && mockSaveGuard.notReady?.startsWith("manifest_")) mockSaveGuard.notReady = null;
    const res: SyncSaveGuardResult = {
      synced: look.installed,
      wrote_file: look.installed && Boolean(p?.force_rescan),
      deferred: false,
      expectation_file_path: look.installed ? `${state.settings.mods_dir}\\${relPath}\\save-guard.json` : null,
      generated_at: generatedAt,
      total_saves: total,
      rescanned_saves: rescanned,
      cached_saves: total - rescanned,
      scan_duration_ms: p?.force_rescan ? 85 : 2,
      message,
    };
    emit("save_guard_updated", total, total, message, null, res);
    return res;
  },
  /** 仅 Mock：e2e / 演示切换进存档保护场景（内置模组版本、没扫描过的存档、闪退排查中） */
  mock_v16_save_guard: (p: {
    builtin_version?: string | null;
    builtin_enabled?: boolean;
    unscanned?: boolean;
    scan_ms?: number;
    bisect_active?: boolean | null;
    builtin_parent_disabled?: boolean;
    force_deferred?: boolean;
    /** 让保护「装好了但没就绪」：DLL 缺失、开关关闭 / 读不出、清单没生成 / 损坏；null 恢复就绪 */
    not_ready?: MockGuardNotReady | null;
  }): SimpleOk => {
    if (p.not_ready !== undefined) {
      mockSaveGuard.notReady = p.not_ready;
      if (p.not_ready === "switch_off" || p.not_ready === "switch_unknown" || p.not_ready === null) {
        st().configs.set(MOCK_BUILTIN_UID, {
          data: { EnableSaveGuard: p.not_ready === "switch_unknown" ? "invalid" : p.not_ready !== "switch_off" },
          labels: { EnableSaveGuard: ["读档时检查缺失模组与方案绑定", null] }, backup: null,
        });
      }
    }
    if (p.builtin_parent_disabled !== undefined) mockSaveGuard.builtinParentDisabled = p.builtin_parent_disabled;
    if (p.force_deferred !== undefined) mockSaveGuard.forceDeferred = p.force_deferred;
    const look = st().npcLook;
    if (p.builtin_version !== undefined) {
      look.installed = p.builtin_version !== null;
      look.installedVersion = p.builtin_version;
    }
    if (p.builtin_enabled !== undefined) look.enabled = p.builtin_enabled;
    if (p.unscanned !== undefined) mockSaveGuard.unscanned = p.unscanned;
    if (p.scan_ms !== undefined) mockSaveGuard.scanMs = p.scan_ms;
    if (p.bisect_active !== undefined) mockSaveGuard.bisectOverride = p.bisect_active;
    return { ok: true, message: "ok" };
  },
  /** 仅 Mock：直接推一条启动进度（layout / 截图用，状态稳定不随时间走） */
  mock_v16_launch_state: (p: { phase: "loading" | "ready" | "timeout" | "exited"; sub_phase_zh?: string; elapsed_ms?: number }): SimpleOk => {
    const state = st();
    if (p.phase === "exited") {
      state.gameRunning = false;
      emit("game_status_changed", 0, 1, "游戏已退出", null, { running: false, game_running: false });
      emit("smapi_launch_update", 0, 0, "游戏已退出", null, { phase: "exited", mods: 0, packs: 0, errors: 0, warnings: 0 });
      // 和后端一样：退出事件先发，save-guard 增量同步排在后面，做完再推 save_guard_updated
      void sleep(400).then(() => emit("save_guard_updated", state.saves.length, state.saves.length, "游戏退出后已同步进存档保护清单", null, null));
      return { ok: true, message: "ok" };
    }
    if (p.phase === "timeout") {
      if (!state.gameRunning) {
        state.gameRunning = true;
        emit("game_status_changed", 1, 1, "StardewModdingAPI.exe 已启动", null, { running: true, pid: 4242 });
      }
      emit("smapi_launch_update", 0, 8, "等了 10 分钟还没到标题画面，已停止计时", null, {
        phase: "timeout",
        errors: 0,
        warnings: 0,
        sub_phase: "timeout",
        sub_phase_zh: "等了 10 分钟还没到标题画面，已停止计时",
        elapsed_ms: 600000,
        title_ready_ms: null,
        boot_run_id: null,
      });
      return { ok: true, message: "ok" };
    }
    if (!state.gameRunning) {
      state.gameRunning = true;
      emit("game_status_changed", 1, 1, "StardewModdingAPI.exe 已启动", null, { running: true, pid: 4242 });
    }
    const ready = p.phase === "ready";
    const elapsed = p.elapsed_ms ?? (ready ? 78800 : 43000);
    emit("smapi_launch_update", ready ? 8 : 5, 8, ready ? "游戏已到标题画面" : (p.sub_phase_zh ?? "内容补丁正在解析 273 个内容包..."), null, {
      phase: p.phase,
      errors: 6,
      warnings: 8,
      sub_phase: ready ? "title_ready" : "cp_first_tick_parse",
      sub_phase_zh: ready ? "游戏已到标题画面" : (p.sub_phase_zh ?? "内容补丁正在解析 273 个内容包..."),
      elapsed_ms: elapsed,
      title_ready_ms: ready ? elapsed : null,
      boot_run_id: ready ? (mockV16Boot.runs[0]?.run_id ?? null) : null,
    });
    return { ok: true, message: "ok" };
  },
  /** 仅 Mock：e2e / 演示切换启动体检场景（SinZ 启停、音乐包状态、旧手工包提示、音频冲突建议） */
  mock_v16_boot: (p: { sinz_enabled?: boolean; stardropium_enabled?: boolean; music_status?: string; notes_zh?: string[]; audio_race?: boolean }): SimpleOk => {
    if (p.sinz_enabled !== undefined) mockV16Boot.sinzEnabled = p.sinz_enabled;
    if (p.stardropium_enabled !== undefined) mockV16Boot.stardropiumEnabled = p.stardropium_enabled;
    if (p.music_status !== undefined) mockV16Boot.musicOpt.status = p.music_status;
    if (p.notes_zh !== undefined) mockV16Boot.musicOpt.notes_zh = p.notes_zh;
    if (p.audio_race !== undefined) mockV16Boot.audioRace = p.audio_race;
    return { ok: true, message: "ok" };
  },
  /** 仅 Mock：演示 / e2e 用的 V1.5 场景开关 */
  mock_v15_scenario: (p: { version_change?: VersionScenario | null; mismatch?: boolean; loaded_save?: string | null }): SimpleOk => {
    const state = st();
    if (p.version_change !== undefined) state.v15.versionChange = p.version_change ? buildVersionChange(p.version_change, state.suites) : null;
    if (p.loaded_save !== undefined) state.v15.nextLoadedSave = p.loaded_save;
    if (p.mismatch !== undefined) {
      const active = state.profiles.find((x) => x.id === state.activeProfileId) ?? null;
      const sv = state.saves.find((x) => x.bound_profile_ids.length > 0 && !(active && x.bound_profile_ids.includes(active.id)));
      state.v15.mismatch = p.mismatch && sv ? buildMismatch(sv, active, state.profiles) : null;
    }
    return { ok: true, message: "ok" };
  },
  get_last_game_exit: () => lastExit,
  rollback_jobs: async (p: RollbackJobsRequest): Promise<RollbackJobsResult> => {
    if (!p.job_ids.length) fail("INVALID_INPUT", "没有要撤销的事务");
    const jobs = [...new Set(p.job_ids)].map((k) => st().jobs.find((j) => j.job_id === k) ?? fail("NOT_FOUND", "事务不存在"));
    jobs.sort((a, b) => b.created_at.localeCompare(a.created_at));
    const r: RollbackJobsResult = { rolled_back: [], already_undone: [], failed_job_id: null, message: "", remaining: [] };
    for (const [i, j] of jobs.entries()) {
      if (!j.can_rollback || j.status === "rolled_back") {
        r.already_undone.push(j.job_id);
        continue;
      }
      try {
        await handlers.rollback_job({ job_id: j.job_id } as never);
        r.rolled_back.push(j.job_id);
      } catch (e) {
        r.failed_job_id = j.job_id;
        r.message = (e as { message?: string }).message ?? "撤销失败";
        r.remaining = jobs.slice(i).map((x) => x.job_id);
        break;
      }
    }
    return r;
  },

  // ── S. V1.6 管家自更新（App Self-Update） ──
  get_app_update_status: (): AppUpdateStatus => buildMockAppUpdateStatus(st(), true),
  check_app_update: async (p: CheckAppUpdateRequest): Promise<AppUpdateStatus> => {
    const state = st();
    const u = state.appUpdate;
    const RELEASES_URL = "https://github.com/Tisu769871669/sdv-mod-manager/releases";
    const SIX_HOURS_MS = 6 * 3600 * 1000;
    u.checkCalls.push({ force: !!p?.force });
    if (!p?.force) {
      // 关闭「启动时自动检查管家更新」开关时，非强制自动检查直接返回本地状态，不模拟联网与推送提醒
      if (!state.settings.auto_check_app_update) {
        return buildMockAppUpdateStatus(state, !!u.lastCheckedAt);
      }
      if (u.lastCheckedAt && Date.now() - Date.parse(u.lastCheckedAt) < SIX_HOURS_MS) {
        return buildMockAppUpdateStatus(state, true);
      }
    }
    await sleep(160);
    if (u.errorMode === "network_error") {
      fail("NETWORK_ERROR", "连不上 GitHub，暂时没法检查新版本。你可以检查网络或代理后重试，或点击「打开下载页」手动查看。", { releases_url: RELEASES_URL });
    }
    if (u.errorMode === "rate_limited") {
      fail("APP_UPDATE_RATE_LIMITED", "GitHub 访问太频繁暂时受限，请稍后再试，或直接打开下载页手动查看新版。", { releases_url: RELEASES_URL });
    }
    u.lastCheckedAt = iso();
    const status = buildMockAppUpdateStatus(state, false);
    if (status.should_prompt && status.latest) {
      emit("app_update_progress", 0, status.latest.asset_size, `发现新版管家 v${status.latest.version}`, null, {
        phase: "available",
        version: status.latest.version,
      });
    }
    return status;
  },
  download_app_update: async (p: DownloadAppUpdateRequest): Promise<AppUpdateDownloadResult> => {
    const state = st();
    const u = state.appUpdate;
    const RELEASES_URL = "https://github.com/Tisu769871669/sdv-mod-manager/releases";
    const exeDir = "E:\\Tools\\SDV-Mod-Manager";
    if (u.downloading) fail("JOB_RUNNING", "正在下载新版管家，请勿重复操作");
    const rel = u.remoteRelease;
    if (!rel || cmpVer(rel.version, u.currentVersion) <= 0) {
      fail("APP_UPDATE_NOT_AVAILABLE", "当前已经是最新版本，无需下载更新");
    }
    if (p?.version && p.version.replace(/^[vV]/, "") !== rel.version) {
      fail("INVALID_INPUT", `请求下载的版本 ${p.version} 与当前检测到的最新版 v${rel.version} 不一致`);
    }
    if (!u.exeDirWritable) {
      fail(
        "APP_UPDATE_DIR_NOT_WRITABLE",
        "管家所在的文件夹没有写入权限，没法自动下载或替换程序。请把整个管家文件夹移到普通盘符目录，或打开下载页手动下载。",
        { exe_dir: exeDir, releases_url: RELEASES_URL },
      );
    }
    if (u.errorMode === "digest_missing" || !rel.sha256) {
      fail("APP_UPDATE_DIGEST_MISSING", "远端发布包缺少 SHA-256 校验摘要，为安全起见已停止自动下载，请打开下载页手动查看。", {
        releases_url: RELEASES_URL,
      });
    }
    const readyPath = `${exeDir}\\.sdv-app-update-ready.exe`;
    if (u.downloadedVersion === rel.version && u.downloadedPath) {
      const status = buildMockAppUpdateStatus(state, true);
      return {
        version: rel.version,
        temp_path: u.downloadedPath,
        size_bytes: rel.asset_size,
        sha256: rel.sha256,
        reused_existing: true,
        message: `v${rel.version} 安装包已就绪并通过校验，可以立即替换更新。`,
        status,
      };
    }
    const jobId = newId("app_upd");
    u.downloading = true;
    u.cancelRequested = false;
    const total = rel.asset_size;
    try {
      const steps = 5;
      for (let i = 1; i <= steps; i++) {
        await sleep(u.downloadStepMs);
        if (u.cancelRequested) {
          emit("app_update_progress", 0, total, "已取消下载新版管家", jobId, {
            phase: "cancelled",
            version: rel.version,
            downloaded_bytes: 0,
            total_bytes: total,
            percent: 0,
          });
          fail("APP_UPDATE_CANCELLED", "已取消下载新版管家，临时文件已清理。");
        }
        if (u.errorMode === "network_error" && i === 3) {
          emit("app_update_progress", Math.round((total * i) / steps), total, "下载中断", jobId, {
            phase: "failed",
            version: rel.version,
            error: "NETWORK_ERROR",
            releases_url: RELEASES_URL,
          });
          fail("NETWORK_ERROR", "下载途中网络连接中断，临时文件已清理。你可以重试，或点击「打开下载页」用浏览器下载。", {
            releases_url: RELEASES_URL,
          });
        }
        const cur = Math.round((total * i) / steps);
        const pct = Math.round((cur / total) * 1000) / 10;
        emit(
          "app_update_progress",
          cur,
          total,
          `正在下载新版管家 v${rel.version}（${(cur / 1048576).toFixed(1)} / ${(total / 1048576).toFixed(1)} MB）…`,
          jobId,
          { phase: "downloading", version: rel.version, downloaded_bytes: cur, total_bytes: total, percent: pct },
        );
      }
      emit("app_update_progress", total, total, "正在核对 SHA-256 文件完整性…", jobId, {
        phase: "verifying",
        version: rel.version,
        downloaded_bytes: total,
        total_bytes: total,
        percent: 100,
      });
      await sleep(60);
      if (u.errorMode === "checksum_mismatch") {
        const badSha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        emit("app_update_progress", total, total, "安装包校验未通过，已自动删除临时文件", jobId, {
          phase: "failed",
          version: rel.version,
          error: "APP_UPDATE_CHECKSUM_MISMATCH",
          releases_url: RELEASES_URL,
        });
        fail(
          "APP_UPDATE_CHECKSUM_MISMATCH",
          "下载的安装包校验未通过（文件可能不完整或损坏），已自动删掉临时文件。请重新下载，或打开下载页手动下载。",
          { expected_sha256: rel.sha256, actual_sha256: badSha, releases_url: RELEASES_URL },
        );
      }
      u.downloadedVersion = rel.version;
      u.downloadedPath = readyPath;
      emit("app_update_progress", total, total, `v${rel.version} 下载并校验完成`, jobId, {
        phase: "verified",
        version: rel.version,
        downloaded_bytes: total,
        total_bytes: total,
        percent: 100,
      });
    } finally {
      u.downloading = false;
      u.cancelRequested = false;
    }
    return {
      version: rel.version,
      temp_path: readyPath,
      size_bytes: total,
      sha256: rel.sha256,
      reused_existing: false,
      message: `v${rel.version} 下载完成并通过 SHA-256 安全校验。`,
      status: buildMockAppUpdateStatus(state, true),
    };
  },
  cancel_app_update_download: (): SimpleOk => {
    const u = st().appUpdate;
    if (u.downloading) {
      u.cancelRequested = true;
      return { ok: true, message: "正在取消下载并清理临时文件…" };
    }
    u.downloadedVersion = null;
    u.downloadedPath = null;
    return { ok: true, message: "已清理待安装的临时更新文件" };
  },
  apply_app_update: async (): Promise<AppUpdateApplyResult> => {
    const state = st();
    const u = state.appUpdate;
    const RELEASES_URL = "https://github.com/Tisu769871669/sdv-mod-manager/releases";
    const exeDir = "E:\\Tools\\SDV-Mod-Manager";
    const exePath = `${exeDir}\\SDV-Mod-Manager.exe`;
    const oldExePath = `${exeDir}\\SDV-Mod-Manager.exe.old`;
    const backupDir = `${DATA_DIR}\\app_update_backup`;
    if (state.gameRunning) {
      fail("GAME_RUNNING", "星露谷或 SMAPI 正在运行，请先退出游戏再替换管家版本。");
    }
    if (!u.exeDirWritable) {
      fail(
        "APP_UPDATE_DIR_NOT_WRITABLE",
        "管家所在的文件夹没有写入权限，没法自动替换程序。请把整个管家文件夹移到普通盘符目录，或打开下载页手动替换。",
        { exe_dir: exeDir, releases_url: RELEASES_URL },
      );
    }
    if (!u.downloadedVersion) {
      fail("APP_UPDATE_NOT_AVAILABLE", "未找到已下载就绪的新版安装包，请先下载新版管家。");
    }
    if (u.errorMode === "file_locked") {
      fail("APP_UPDATE_FILE_LOCKED", "新版安装包正被杀毒软件或其他程序临时占用（已重试 5 次），当前管家没有改动。请稍后重试，或打开下载页手动更新。", {
        exe_dir: exeDir,
        releases_url: RELEASES_URL,
      });
    }
    if (u.errorMode === "swap_broken_steps") {
      // 第二轮后端：rename_steps 按顺序列出全部改名（先移走占用正式文件名的程序，再还原旧版）。
      fail(
        "APP_UPDATE_SWAP_BROKEN",
        "替换管家程序时中途失败，自动还原也失败了。请按顺序手动改名：先把「SDV-Mod-Manager.exe」改名为「SDV-Mod-Manager.exe.failed」，再把「SDV-Mod-Manager.exe.old」改名为「SDV-Mod-Manager.exe」。",
        {
          rename_steps: [
            { from_filename: "SDV-Mod-Manager.exe", to_filename: "SDV-Mod-Manager.exe.failed" },
            { from_filename: "SDV-Mod-Manager.exe.old", to_filename: "SDV-Mod-Manager.exe" },
          ],
          from_filename: "SDV-Mod-Manager.exe.old",
          to_filename: "SDV-Mod-Manager.exe",
          from_path: oldExePath,
          to_path: exePath,
          exe_dir: exeDir,
          swap_error: "拒绝访问。 (os error 5)",
          heal_error: "另一个程序正在使用此文件，进程无法访问。 (os error 32)",
          releases_url: RELEASES_URL,
        },
      );
    }
    if (u.errorMode === "swap_broken") {
      fail(
        "APP_UPDATE_SWAP_BROKEN",
        "替换管家程序时中途失败，自动把备份改回原名也失败了。请手动把「SDV-Mod-Manager.exe.old」改名为「SDV-Mod-Manager.exe」，再双击启动管家。",
        {
          from_filename: "SDV-Mod-Manager.exe.old",
          to_filename: "SDV-Mod-Manager.exe",
          from_path: oldExePath,
          to_path: exePath,
          exe_dir: exeDir,
          swap_error: "拒绝访问。 (os error 5)",
          heal_error: "另一个程序正在使用此文件，进程无法访问。 (os error 32)",
          releases_url: RELEASES_URL,
        },
      );
    }
    const targetVersion = u.downloadedVersion;
    const prevVersion = u.currentVersion;
    await sleep(100);
    u.rollbackSettingsSnap = clone(state.settings);
    u.canRollback = true;
    u.rollbackVersion = prevVersion;
    u.rollbackBackedUpAt = iso();
    u.downloadedVersion = null;
    u.downloadedPath = null;
    u.pendingRestart = true;
    u.pendingRestartVersion = targetVersion;
    u.restartReason = "upgrade";
    if (u.skippedVersion === targetVersion) u.skippedVersion = null;
    emit("app_update_progress", 1, 1, `新版 v${targetVersion} 已替换就绪，重启管家完成更新`, null, {
      phase: "applied",
      version: targetVersion,
    });
    return {
      previous_version: prevVersion,
      target_version: targetVersion,
      exe_path: exePath,
      old_exe_path: oldExePath,
      backup_dir: backupDir,
      message: `新版 v${targetVersion} 已替换就绪（上一版程序与数据已自动备份），重启管家完成更新。`,
      status: buildMockAppUpdateStatus(state, true),
    };
  },
  rollback_app_update: async (): Promise<AppUpdateRollbackResult> => {
    const state = st();
    const u = state.appUpdate;
    const exePath = "E:\\Tools\\SDV-Mod-Manager\\SDV-Mod-Manager.exe";
    if (state.gameRunning) {
      fail("GAME_RUNNING", "星露谷或 SMAPI 正在运行，请先退出游戏再回退管家版本。");
    }
    // rollback_bisect：模拟界面上的状态还没刷新、后端先以「排查进行中」拒绝（status 里的 bisect_active 不变）
    if (u.errorMode === "rollback_bisect" || (u.bisectOverride ?? mockBisectActive())) {
      fail("APP_UPDATE_ROLLBACK_BISECT_ACTIVE", "正在进行闪退排查，请先在「问题修复」页完成或取消排查，再回到上一版。");
    }
    if (!u.canRollback) {
      fail("APP_UPDATE_BACKUP_MISSING", "找不到上一版程序（.exe.old）或升级前数据备份，为保护当前数据无法回退。");
    }
    if (u.errorMode === "rollback_rescue") {
      fail("IO_ERROR", "回退时写回设置失败，把数据恢复到回退前也没完全成功。回退前的数据库和设置已经另存了一份，请不要删除那个文件夹。", {
        guard_dir: `${DATA_DIR}\\app_update_rollback_rescue-20261218-4d5e6f`,
        releases_url: "https://github.com/Tisu769871669/sdv-mod-manager/releases",
      });
    }
    await sleep(100);
    const restoredVersion = u.rollbackVersion;
    const hadSettings = !!u.rollbackSettingsSnap;
    if (u.rollbackSettingsSnap) {
      state.settings = clone(u.rollbackSettingsSnap);
    }
    u.canRollback = false;
    u.rollbackVersion = null;
    u.rollbackBackedUpAt = null;
    u.rollbackSettingsSnap = null;
    u.pendingRestart = true;
    u.pendingRestartVersion = restoredVersion;
    u.restartReason = "rollback";
    return {
      restored_version: restoredVersion,
      exe_path: exePath,
      restored_db: true,
      restored_settings: hadSettings,
      must_restart_immediately: true,
      message: `已换回上一版管家${restoredVersion ? `（v${restoredVersion}）` : ""}并还原升级前的数据，重启管家即可生效。`,
      status: buildMockAppUpdateStatus(state, true),
    };
  },
  skip_app_update_version: (p: SkipAppUpdateRequest): AppUpdateStatus => {
    const state = st();
    const v = p?.version?.trim().replace(/^[vV]/, "") || null;
    state.appUpdate.skippedVersion = v;
    return buildMockAppUpdateStatus(state, true);
  },
  restart_app: (): SimpleOk => {
    const u = st().appUpdate;
    if (u.errorMode === "restart_failed") {
      fail("APP_UPDATE_RESTART_FAILED", "没能重新打开管家（目标程序可能被杀毒软件拦截或隔离），当前管家没有退出。", {
        exe_path: "E:\\Tools\\SDV-Mod-Manager\\SDV-Mod-Manager.exe",
        releases_url: "https://github.com/Tisu769871669/sdv-mod-manager/releases",
      });
    }
    if (u.errorMode === "restart_lock_timeout") {
      // 第二轮后端：单实例锁 5 秒内没确认释放时不启动新进程、不带 details，允许重试
      fail("APP_UPDATE_RESTART_FAILED", "管家没能在 5 秒内确认释放单实例锁，为避免同时开两个管家，这次没有重启。请再试一次，或先关闭当前管家再重新打开。");
    }
    if (u.pendingRestart && u.pendingRestartVersion) {
      u.currentVersion = u.pendingRestartVersion;
    }
    u.pendingRestart = false;
    u.pendingRestartVersion = null;
    u.restartReason = null;
    return { ok: true, message: "浏览器预览模式：已模拟重启并切换到目标版本" };
  },
  /** 仅 Mock：e2e 读取前端调过的 check_app_update 记录 */
  mock_v16_app_update_calls: () => ({ checks: clone(st().appUpdate.checkCalls) }),
  /** 仅 Mock：演示与前端 e2e 切换自更新测试场景 */
  mock_v16_app_update: (p: {
    error_mode?: MockAppUpdateState["errorMode"];
    exe_dir_writable?: boolean;
    /** 强制「闪退排查进行中」；null = 看真实排查状态 */
    bisect_active?: boolean | null;
    /** 演示更新说明正文（e2e 测 Markdown 显示） */
    release_body?: string;
    /** 只改后端的游戏运行状态、不推事件（模拟没经过管家、直接从 Steam 启动的游戏） */
    game_running_silent?: boolean;
    remote_version?: string | null;
    can_rollback?: boolean;
    rollback_version?: string | null;
    /** 仅 Mock：把自更新状态整个复位到刚打开时（layout 场景之间用） */
    reset?: boolean;
    /** 仅 Mock：模拟游戏开着 / 已退出（同时推送 game_status_changed） */
    game_running?: boolean;
    download_step_ms?: number;
  }): AppUpdateStatus => {
    const state = st();
    if (p.reset) {
      state.appUpdate = initialAppUpdate();
      // 和后端启动检查一样推一条「发现新版」，让界面刷新状态
      emit("app_update_progress", 0, 0, `发现管家新版本 v${MOCK_REMOTE_VERSION}`, null, { phase: "available", version: MOCK_REMOTE_VERSION });
    }
    const u = state.appUpdate;
    if (p.error_mode !== undefined) u.errorMode = p.error_mode;
    if (p.exe_dir_writable !== undefined) u.exeDirWritable = p.exe_dir_writable;
    if (p.remote_version !== undefined) {
      if (p.remote_version === null) {
        u.remoteRelease = null;
      } else if (u.remoteRelease) {
        const clean = p.remote_version.replace(/^[vV]/, "");
        u.remoteRelease = { ...u.remoteRelease, version: clean, tag_name: `v${clean}`, name: `v${clean}` };
      }
    }
    if (p.can_rollback !== undefined) u.canRollback = p.can_rollback;
    if (p.rollback_version !== undefined) u.rollbackVersion = p.rollback_version;
    if (p.download_step_ms !== undefined) u.downloadStepMs = p.download_step_ms;
    if (p.bisect_active !== undefined) u.bisectOverride = p.bisect_active;
    if (p.release_body !== undefined && u.remoteRelease) u.remoteRelease = { ...u.remoteRelease, body: p.release_body };
    if (p.game_running_silent !== undefined) state.gameRunning = p.game_running_silent;
    if (p.game_running !== undefined && p.game_running !== state.gameRunning) {
      state.gameRunning = p.game_running;
      emit("game_status_changed", 1, 1, p.game_running ? "StardewModdingAPI.exe 已启动" : "游戏已退出", null, { running: p.game_running });
    }
    return buildMockAppUpdateStatus(state, true);
  },
  // Q. V1.6 启动加速与耗时体检（与第二阶段真实后端 1:1 对齐的演示数据与有状态开关）
  list_boot_runs: (p?: ListBootRunsRequest): BootRunListResponse => {
    const limit = Math.min(Math.max(p?.limit ?? 50, 1), 50);
    const filtered = p?.profile_id
      ? mockV16Boot.runs.filter((r) => r.profile_id === p.profile_id)
      : mockV16Boot.runs;
    const runs = filtered.slice(0, limit);
    const completed = filtered.filter((r) => r.status === "completed" && r.total_to_title_ms != null);
    const totals = completed.map((r) => r.total_to_title_ms!).sort((a, b) => a - b);
    const median =
      totals.length === 0
        ? null
        : totals.length % 2 === 1
          ? totals[Math.floor(totals.length / 2)]
          : Math.floor((totals[totals.length / 2 - 1] + totals[totals.length / 2]) / 2);
    return {
      runs: clone(runs),
      total_recorded: mockV16Boot.runs.length,
      retention_limit: 50,
      log_snapshot_retention_limit: 20,
      latest_completed: completed[0] ? clone(completed[0]) : null,
      latest_diff: completed.length >= 2 ? clone(mockV16Boot.latestDiff) : null,
      fastest_total_ms: totals[0] ?? null,
      median_total_ms: median,
    };
  },
  get_boot_run_detail: (p?: BootRunDetailRequest): BootRunDetailResponse => {
    const target = p?.run_id
      ? (mockV16Boot.runs.find((r) => r.run_id === p.run_id) ?? fail("NOT_FOUND", `找不到启动记录：${p.run_id}`))
      : (mockV16Boot.runs[0] ?? null);
    const breakdown = clone(mockV16Boot.breakdown);
    breakdown.advisories = buildMockBootAdvisories(true);
    return {
      run: target ? clone(target) : null,
      log_path: p?.log_path ?? (target ? `boot_logs/${target.run_id}.txt` : "SMAPI-latest.txt"),
      breakdown,
      diff: target?.run_id === mockV16Boot.runs[0]?.run_id ? clone(mockV16Boot.latestDiff) : null,
    };
  },
  preview_boot_optimizations: (): BootOptimizationPreviewResponse => ({
    items: [clone(mockV16Boot.musicOpt)],
    advisories: buildMockBootAdvisories(false),
  }),
  apply_boot_optimization: (p: ApplyBootOptimizationRequest): BootOptimizationActionResult => {
    if (p.optimization_id !== "music_stream_vorbis") fail("NOT_FOUND", `未知的启动优化项：${p.optimization_id}`);
    if (!p.dry_run && st().gameRunning) fail("GAME_RUNNING", "游戏运行中，无法写入优化内容包");
    if (p.dry_run) {
      return {
        optimization_id: p.optimization_id,
        action: "dry_run",
        dry_run: true,
        job_id: null,
        trash_id: null,
        patched_mod_count: mockV16Boot.musicOpt.eligible_mod_count,
        patched_track_count: mockV16Boot.musicOpt.eligible_track_count,
        patched_ogg_bytes: mockV16Boot.musicOpt.eligible_ogg_bytes,
        message: "预览生成「[管家] 音乐边播边读」（覆盖 6 个音乐包、52 首 Music 长音轨）",
        item: clone(mockV16Boot.musicOpt),
      };
    }
    const prev = mockV16Boot.musicOpt.status;
    mockV16Boot.musicOpt.status = "applied";
    const action = prev === "disabled" ? "enabled" : prev === "outdated" ? "updated" : prev === "applied" ? "noop" : "applied";
    const jobId =
      action === "noop"
        ? null
        : recordJob(
            {
              job_type: "install",
              summary: "应用启动加速：[管家] 音乐边播边读（1 项）",
              affected_count: 1,
              can_rollback: true,
              duration_ms: 18,
              details_json: null,
            },
            () => {
              mockV16Boot.musicOpt.status = prev;
            },
          );
    return {
      optimization_id: p.optimization_id,
      action,
      dry_run: false,
      job_id: jobId,
      trash_id: null,
      patched_mod_count: mockV16Boot.musicOpt.eligible_mod_count,
      patched_track_count: mockV16Boot.musicOpt.eligible_track_count,
      patched_ogg_bytes: mockV16Boot.musicOpt.eligible_ogg_bytes,
      message: "已生成并启用「[管家] 音乐边播边读」（覆盖 6 个音乐包、52 首 Music 长音轨），下次启动游戏生效（可随时在后悔药撤销）",
      item: clone(mockV16Boot.musicOpt),
    };
  },
  revert_boot_optimization: (p: RevertBootOptimizationRequest): BootOptimizationActionResult => {
    if (p.optimization_id !== "music_stream_vorbis") fail("NOT_FOUND", `未知的启动优化项：${p.optimization_id}`);
    if (!p.dry_run && st().gameRunning) fail("GAME_RUNNING", "游戏运行中，无法撤销优化内容包");
    const mode = p.mode ?? "trash";
    if (mode !== "trash" && mode !== "disable") fail("INVALID_INPUT", "不支持的撤销模式");
    if (p.dry_run) {
      return {
        optimization_id: p.optimization_id,
        action: "dry_run",
        dry_run: true,
        job_id: null,
        trash_id: null,
        patched_mod_count: mockV16Boot.musicOpt.eligible_mod_count,
        patched_track_count: mockV16Boot.musicOpt.eligible_track_count,
        patched_ogg_bytes: mockV16Boot.musicOpt.eligible_ogg_bytes,
        message:
          mode === "disable"
            ? "预览原地停用「[管家] 音乐边播边读」（仅处理管家自己的包，不会自动重新启用其他手工包）"
            : "预览将「[管家] 音乐边播边读」软卸载移入回收站（仅处理管家自己的包，不会自动重新启用其他手工包）",
        item: clone(mockV16Boot.musicOpt),
      };
    }
    const prev = mockV16Boot.musicOpt.status;
    mockV16Boot.musicOpt.status = mode === "disable" ? "disabled" : "not_applied";
    const trashId = mode === "trash" ? `trash_boot_${Date.now()}` : null;
    const jobId = recordJob(
      {
        job_type: mode === "disable" ? "toggle" : "uninstall",
        summary: mode === "disable" ? "停用启动加速：[管家] 音乐边播边读" : "移入回收站：[管家] 音乐边播边读",
        affected_count: 1,
        can_rollback: true,
        duration_ms: 12,
        details_json: null,
      },
      () => {
        mockV16Boot.musicOpt.status = prev;
      },
    );
    return {
      optimization_id: p.optimization_id,
      action: mode === "disable" ? "disabled" : "trashed",
      dry_run: false,
      job_id: jobId,
      trash_id: trashId,
      patched_mod_count: mockV16Boot.musicOpt.eligible_mod_count,
      patched_track_count: mockV16Boot.musicOpt.eligible_track_count,
      patched_ogg_bytes: mockV16Boot.musicOpt.eligible_ogg_bytes,
      message:
        mode === "disable"
          ? "已停用「[管家] 音乐边播边读」（仅处理管家自己的包，不会自动重新启用其他手工包）"
          : "已将「[管家] 音乐边播边读」移入回收站（仅处理管家自己的包，不会自动重新启用其他手工包）",
      item: clone(mockV16Boot.musicOpt),
    };
  },
});

/** 仅 Mock：进存档保护的演示场景状态 */
type MockGuardNotReady = "dll_missing" | "switch_off" | "switch_unknown" | "manifest_missing" | "manifest_broken" | "manifest_corrupt" | "manifest_unsupported" | "manifest_bisect_stale";
const mockSaveGuard: {
  unscanned: boolean;
  scanning: boolean;
  scanMs: number;
  bisectOverride: boolean | null;
  builtinParentDisabled: boolean;
  forceDeferred: boolean;
  notReady: MockGuardNotReady | null;
} = {
  notReady: null,
  unscanned: false,
  scanning: false,
  scanMs: 1500,
  bisectOverride: null,
  builtinParentDisabled: false,
  forceDeferred: false,
};

/** 演示用的远端新版本号：工程版本的下一个小版本（1.6.0 → 1.7.0） */
const MOCK_REMOTE_VERSION = (() => {
  const [a, b] = APP_VERSION.split(".");
  return `${a}.${Number(b) + 1}.0`;
})();

/** V1.6 S 节：自更新 mock 的初始状态（mock_v16_app_update({ reset: true }) 也用它复位） */
function initialAppUpdate(): MockAppUpdateState {
  // 「当前版本」就是工程版本（package.json），演示用的远端版本永远是下一个小版本，不会出现 v1.6.0 → v1.6.0
  const remote = MOCK_REMOTE_VERSION;
  return {
    currentVersion: APP_VERSION,
    remoteRelease: {
      version: remote,
      tag_name: `v${remote}`,
      name: `v${remote}`,
      published_at: iso(45),
      body: [
        "浏览器预览里的演示更新说明：这一版修了一些小问题，顺手把管家自更新做得更顺。",
        "",
        "### Added",
        "- **管家自更新**：下载完成自动校验 SHA-256，替换前自动备份，随时可以回到上一版。",
        "",
        "### Fixed",
        "- 修好了几处窄窗口下文字被挤的问题。",
      ].join("\n"),
      html_url: `https://github.com/Tisu769871669/sdv-mod-manager/releases/tag/v${remote}`,
      asset_name: "SDV-Mod-Manager.exe",
      asset_size: 35_618_816,
      download_url: `https://github.com/Tisu769871669/sdv-mod-manager/releases/download/v${remote}/SDV-Mod-Manager.exe`,
      digest: "sha256:3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168",
      sha256: "3e15be02567e66ff5daad3a11babb5f03313d329313c65f221fe4a2ac2258168",
    },
    skippedVersion: null,
    lastCheckedAt: iso(30),
    downloading: false,
    cancelRequested: false,
    downloadedVersion: null,
    downloadedPath: null,
    pendingRestart: false,
    pendingRestartVersion: null,
    restartReason: null,
    canRollback: false,
    rollbackVersion: null,
    rollbackBackedUpAt: null,
    rollbackSettingsSnap: null,
    exeDirWritable: true,
    errorMode: "none",
    downloadStepMs: 90,
    checkCalls: [],
    bisectOverride: null,
  };
}

function buildMockAppUpdateStatus(state: State, fromCache: boolean): AppUpdateStatus {
  const u = state.appUpdate;
  const latest = u.remoteRelease ? clone(u.remoteRelease) : null;
  const hasUpdate = !!latest && cmpVer(latest.version, u.currentVersion) > 0;
  const isSkipped = !!latest && hasUpdate && u.skippedVersion === latest.version;
  const shouldPrompt = hasUpdate && !isSkipped && !u.pendingRestart;
  return {
    current_version: u.currentVersion,
    has_update: hasUpdate,
    is_skipped: isSkipped,
    should_prompt: shouldPrompt,
    skipped_version: u.skippedVersion,
    last_checked_at: u.lastCheckedAt,
    from_cache: fromCache,
    latest,
    downloading: u.downloading,
    downloaded_version: u.downloadedVersion,
    downloaded_path: u.downloadedPath,
    pending_restart: u.pendingRestart,
    pending_restart_version: u.pendingRestartVersion,
    restart_reason: u.restartReason,
    can_rollback: u.canRollback,
    rollback_version: u.rollbackVersion,
    rollback_backed_up_at: u.rollbackBackedUpAt,
    exe_path: "E:\\Tools\\SDV-Mod-Manager\\SDV-Mod-Manager.exe",
    exe_dir_writable: u.exeDirWritable,
    game_running: state.gameRunning,
    bisect_active: u.bisectOverride ?? mockBisectActive(),
    // 回退后数据库已是旧版结构，只能立即重启（和后端一样：pending 且原因是回退）
    must_restart_immediately: u.pendingRestart && u.restartReason === "rollback",
    releases_page_url: "https://github.com/Tisu769871669/sdv-mod-manager/releases",
  };
}

// ─────────────── V1.6 Q 节最小演示状态（按 450 模组实测日志量级构造） ───────────────

const mockBootStages: BootStageTiming[] = [
  { stage_key: "smapi_init", order: 1, title_zh: "SMAPI 与游戏底层启动", duration_ms: 3000, share_pct: 3.8, start_offset_ms: 0, end_offset_ms: 3000, start_line: 1, end_line: 8, explain_zh: "启动 .NET 运行时、游戏底层引擎与安全扫描", internal_elapsed_ms: 404 },
  { stage_key: "mod_metadata_scan", order: 2, title_zh: "扫描模组清单与依赖排序", duration_ms: 3000, share_pct: 3.8, start_offset_ms: 3000, end_offset_ms: 6000, start_line: 8, end_line: 44, explain_zh: "遍历 Mods 目录全部文件夹、读取 manifest.json 并计算拓扑加载顺序", internal_elapsed_ms: null },
  { stage_key: "dll_load_and_entry", order: 3, title_zh: "加载 C# 模组与初始化", duration_ms: 14000, share_pct: 17.9, start_offset_ms: 6000, end_offset_ms: 20000, start_line: 44, end_line: 2225, explain_zh: "加载并兼容改写 175 个 C# 功能模组、登记 273 个内容包并执行 Entry 初始化（整段归属全体 C# 模组）", internal_elapsed_ms: null },
  { stage_key: "game_load_content", order: 4, title_zh: "游戏核心资源初始化", duration_ms: 2000, share_pct: 2.6, start_offset_ms: 20000, end_offset_ms: 22000, start_line: 2225, end_line: 2385, explain_zh: "初始化游戏图形窗口、基础字体与声库（游戏内部总耗时 17.5 秒，前段与模组加载并发重叠）", internal_elapsed_ms: 17453 },
  { stage_key: "game_launched_event", order: 5, title_zh: "框架启动钩子（FS / AT 等）", duration_ms: 6000, share_pct: 7.7, start_offset_ms: 22000, end_offset_ms: 28000, start_line: 2385, end_line: 4530, explain_zh: "Fashion Sense、Alternative Textures、Better Crafting 等框架加载附加素材与注册配置菜单", internal_elapsed_ms: null },
  { stage_key: "cp_first_tick_parse", order: 6, title_zh: "内容补丁首帧解析", duration_ms: 15000, share_pct: 19.2, start_offset_ms: 28000, end_offset_ms: 43000, start_line: 4530, end_line: 4596, explain_zh: "内容补丁（Content Patcher）首帧集中解析全部内容包与动态条件（共 273 个内容包联合求值，不归咎于单个包）", internal_elapsed_ms: null },
  { stage_key: "first_tick_asset_propagation", order: 7, title_zh: "首帧资源与音频生效", duration_ms: 17000, share_pct: 21.8, start_offset_ms: 43000, end_offset_ms: 60000, start_line: 4596, end_line: 6020, explain_zh: "首帧应用核心数据、人物贴图与 25 个音频包的改动", internal_elapsed_ms: null },
  { stage_key: "locale_switch_propagation", order: 8, title_zh: "中文界面与大贴图就绪", duration_ms: 18000, share_pct: 23.1, start_offset_ms: 60000, end_offset_ms: 78000, start_line: 6020, end_line: 6961, explain_zh: "切换到中文界面后重新加载本地化文本与界面大贴图（含「DBB's Victorian Gothic UI」、「猫露谷物语Cat Valley UI」叠加合成界面精灵表）", internal_elapsed_ms: null },
];

const mockSlowMods: BootModTimingAttribution[] = [
  { mod_name: "DBB's Victorian Gothic UI", matched_suite_key: null, display_name: "DBB's Victorian Gothic UI", category: "[1]美化包", duration_ms: 13000, hit_count: 4, stage_key: "locale_switch_propagation", evidence_kind: "smapi_asset_edit", confidence: "high", target_assets: ["LooseSprites/Cursors"], line_numbers: [4858, 6310, 6321, 6332], summary_zh: "4 次加载或合成 LooseSprites/Cursors，累计约 13 秒" },
  { mod_name: "猫露谷物语Cat Valley UI", matched_suite_key: null, display_name: "猫露谷物语Cat Valley UI", category: "[1]未分类", duration_ms: 8000, hit_count: 4, stage_key: "locale_switch_propagation", evidence_kind: "smapi_asset_edit", confidence: "high", target_assets: ["LooseSprites/Cursors"], line_numbers: [4856, 6308, 6319, 6330], summary_zh: "4 次加载或合成 LooseSprites/Cursors，累计约 8 秒" },
];

const mockAdvisories: BootHealthAdvisory[] = [
  {
    advisory_id: "duplicate_ui_themes",
    severity: "recommend",
    title_zh: "同时开启了多套界面美化包，重复合成超大界面贴图",
    detail_zh: "本次启动期间「DBB's Victorian Gothic UI」（约 13s）、「猫露谷物语Cat Valley UI」（约 8s）同时反复编辑了界面总贴图 LooseSprites/Cursors，合计耗时约 21 秒。",
    estimated_saving_zh: "在「界面美化」单选组里只留一套，预计可省下约 8 秒",
    action_kind: "open_exclusive_group",
    action_target: "ui_themes",
    related_suite_keys: [],
    suggested_action: null,
  },
  {
    advisory_id: "integrated_gpu_detected",
    severity: "info",
    title_zh: "游戏当前运行在核显（集成显卡）上",
    detail_zh: "SMAPI 日志显示当前渲染显卡为「Intel(R) RaptorLake-S Mobile Graphics Controller」。若电脑配有独立显卡，在 Windows 图形设置中把 StardewModdingAPI.exe 设为「高性能」可加快高清贴图上传。",
    estimated_saving_zh: null,
    action_kind: "system_graphics_guide",
    action_target: null,
    related_suite_keys: [],
    suggested_action: null,
  },
];

function buildMockBootAdvisories(includeHistoricalConflict: boolean): BootHealthAdvisory[] {
  const list = clone(mockAdvisories);
  const bothEnabled = mockV16Boot.sinzEnabled && mockV16Boot.stardropiumEnabled;
  if (bothEnabled || includeHistoricalConflict) {
    list.unshift({
      advisory_id: "stardropium_sinz_cache_conflict",
      severity: "recommend",
      title_zh: "Stardropium 与 SinZational Speedy Solutions 发生图片缓存避让冲突",
      detail_zh: "日志显示 Stardropium 检测到 SinZational Speedy Solutions 后主动关闭了自己的图片缓存（Delegating ModContentManager image cache），而 SinZ 默认关闭 EnableImageCache，导致界面大贴图在阶段 8 连续 3 轮无缓存重算（本阶段耗时约 18 秒）。建议停用 SinZational Speedy Solutions，改由 Stardropium 接管缓存并配合管家的「[管家] 音乐边播边读」加速。",
      estimated_saving_zh: "停用冲突的 SinZational Speedy Solutions 后，实测阶段 8 可省下约 14~18 秒",
      action_kind: bothEnabled ? "toggle_mods" : "open_mod_config",
      action_target: "nexus:37301",
      related_suite_keys: ["nexus:37301", "nexus:52803"],
      suggested_action: bothEnabled
        ? {
            kind: "toggle_mods",
            target_type: "suite",
            suite_key: "nexus:37301",
            display_name: "SinZational Speedy Solutions",
            enable: false,
            currently_enabled: true,
            consequence_zh: "停用 SinZational Speedy Solutions 后，改由 Stardropium 接管贴图缓存并配合「[管家] 音乐边播边读」，实测可省下约 14~18 秒启动时间，同时修好它的多线程音频竞争导致的丢音效报错；但它另外开启的游戏内切地图加速（EnableSlowGameLocationLoaderBypass）这部分尚未做长玩实测。停用走管家事务，可随时在「后悔药」里一键还原。",
          }
        : null,
    });
  }
  if (mockV16Boot.audioRace && mockV16Boot.sinzEnabled) {
    list.push({
      advisory_id: "speedy_audio_file_lock_race",
      severity: "warning",
      title_zh: "SinZational Speedy Solutions 的多线程音频读取偶尔抢同一个文件",
      detail_zh: "日志里有 2 次「The process cannot access the file … because it is being used by another process」，出在 SinZ 并发预读音乐文件时。表现是偶尔某首歌或音效没声音，不影响存档。",
      estimated_saving_zh: null,
      action_kind: "none",
      action_target: null,
      related_suite_keys: ["nexus:37301"],
      suggested_action: null,
    });
  }
  return list;
}

const mockV16Boot: {
  sinzEnabled: boolean;
  stardropiumEnabled: boolean;
  /** 仅 Mock：是否附带 SinZ 多线程音频读文件冲突（speedy_audio_file_lock_race）建议 */
  audioRace: boolean;
  breakdown: BootTimingBreakdown;
  runs: BootRunSummary[];
  latestDiff: BootRunDiff;
  musicOpt: BootOptimizationItemPreview;
} = {
  sinzEnabled: true,
  stardropiumEnabled: true,
  audioRace: true,
  breakdown: {
    timing_source: "live_watch",
    precision_ms: 500,
    reached_title_ready: true,
    title_ready_anchor: "locale_set",
    title_ready_line: 6961,
    process_spawn_ms: 320,
    mods_ready_ms: 20220,
    total_to_title_ms: 78800,
    gpu_name: "Intel(R) RaptorLake-S Mobile Graphics Controller",
    is_integrated_gpu: true,
    stages: mockBootStages,
    slow_mods: mockSlowMods,
    advisories: mockAdvisories,
  },
  runs: [
    {
      run_id: "boot_20261217_1053",
      launched_at: "2026-12-17T02:53:10Z",
      ready_at: "2026-12-17T02:54:29Z",
      status: "completed",
      profile_id: "prof_full",
      profile_name: "SVE 全扩展主档",
      target_save_folder: null,
      game_version: "1.6.15",
      smapi_version: "4.5.2",
      enabled_suite_count: 389,
      enabled_component_count: 448,
      loaded_mod_count: 175,
      content_pack_count: 273,
      mods_fingerprint: "8c24f9b103e7d64a",
      timing_source: "live_watch",
      mods_ready_ms: 20220,
      total_to_title_ms: 78800,
      delta_vs_prev_ms: -38700,
      diff_summary_zh: "比上次快了 39 秒，期间启用了「[管家] 音乐边播边读」",
      top_stages: [mockBootStages[7], mockBootStages[6], mockBootStages[5]],
      top_slow_mods: mockSlowMods,
      applied_optimizations: ["music_stream_vorbis"],
      has_log_snapshot: true,
    },
    {
      run_id: "boot_20261217_1050",
      launched_at: "2026-12-17T02:50:38Z",
      ready_at: "2026-12-17T02:52:35Z",
      status: "completed",
      profile_id: "prof_full",
      profile_name: "SVE 全扩展主档",
      target_save_folder: null,
      game_version: "1.6.15",
      smapi_version: "4.5.2",
      enabled_suite_count: 389,
      enabled_component_count: 447,
      loaded_mod_count: 175,
      content_pack_count: 272,
      mods_fingerprint: "4a18d209f7c11e52",
      timing_source: "live_watch",
      mods_ready_ms: 46330,
      total_to_title_ms: 117500,
      delta_vs_prev_ms: null,
      diff_summary_zh: null,
      top_stages: [mockBootStages[2], mockBootStages[6], mockBootStages[7]],
      top_slow_mods: mockSlowMods,
      applied_optimizations: [],
      has_log_snapshot: true,
    },
  ],
  latestDiff: {
    previous_run_id: "boot_20261217_1050",
    previous_launched_at: "2026-12-17T02:50:38Z",
    previous_profile_name: "SVE 全扩展主档",
    previous_total_ms: 117500,
    delta_ms: -38700,
    fingerprint_changed: true,
    installed: [],
    uninstalled: [],
    updated: [],
    enabled: [],
    disabled: [],
    optimization_changes: ["启用了「[管家] 音乐边播边读」"],
    summary_zh: "比上次快了 39 秒，期间启用了「[管家] 音乐边播边读」",
  },
  musicOpt: {
    optimization_id: "music_stream_vorbis",
    title_zh: "[管家] 音乐边播边读",
    builtin_unique_id: "SdvModManager.MusicStream",
    target_rel_path: "[管家] 音乐边播边读",
    status: "not_applied",
    zero_gameplay_impact: true,
    what_it_does_zh: "自动把大型音乐包里未开启流式读取的 Music 类长 OGG 曲目设为边播边读（StreamedVorbis: true），免除启动时一次性把整首歌解压进内存。",
    safety_boundaries_zh: [
      "只处理 Category 为 Music 且体积 ≥ 128 KB 的无动态条件长 OGG 音轨",
      "绝不改音量、循环与分类，绝不触碰 Sound 音效与 .wav 文件",
      "生成、停用与移入回收站全部走管家事务，可随时一键撤销",
    ],
    eligible_mod_count: 6,
    eligible_track_count: 52,
    eligible_ogg_bytes: 63163481,
    already_streamed_track_count: 92,
    untouched_sound_or_wav_count: 148,
    external_accelerator_detected: null,
    expected_benefit_zh: "可避免启动时一次性把 60.2 MiB（52 首）音乐解压成未压缩音频；标准音频管线下实测可省下十余至二十余秒启动等待并减少约 500 MB+ 内存占用。",
    notes_zh: [],
    affected_mods: [
      { suite_key: "nexus:7286", unique_id: "Rafseazz.RSVCP", display_name: "Ridgeside Village", category: "[1]里村", eligible_music_track_count: 37, eligible_ogg_bytes: 33072128, already_streamed_count: 0, untouched_sound_count: 0, untouched_ambient_count: 0, sample_cue_ids: ["SincereSteps", "FallInRidgeside", "AlissaConcert", "JunePiano", "WinterMountain"] },
      { suite_key: null, unique_id: "Kana.WeatherWonders", display_name: "Weather Wonders", category: "[1]大型拓展", eligible_music_track_count: 5, eligible_ogg_bytes: 19209912, already_streamed_count: 0, untouched_sound_count: 4, untouched_ambient_count: 5, sample_cue_ids: ["Kana.WeatherWonders_BlueMoonMusic", "Kana.WeatherWonders_HeatwaveMusic", "Kana.WeatherWonders_BloodMoonMusic"] },
    ],
  },
};

// ─────────────────────────── entry ───────────────────────────

export async function mockInvoke<R>(command: string, payload?: unknown): Promise<R> {
  const h = handlers[command];
  await sleep(40 + Math.random() * 120);
  if (!h) fail("INTERNAL_ERROR", `Mock 后端未实现命令：${command}`);
  const result = await (h as (p: unknown) => unknown)(payload ?? {});
  return clone(result) as R;
}

export const MOCK_COMMANDS = Object.keys(handlers);
