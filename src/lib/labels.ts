/** 枚举 → 中文标签 & 语义色调 */
import type {
  AppEventType,
  CompatStatus,
  LogFixKind,
  DependencyIssue,
  DualTrackStatus,
  I18nStrategy,
  JobRecord,
  LocalizationMode,
  PriorityTier,
  SourceType,
  StagingItem,
  StagingRole,
  TranslateI18nRequest,
  TranslationKind,
} from "./ipc-types";

import type { Tone } from "../components/ui";
export type { Tone };

export const DUAL_TRACK: Record<DualTrackStatus, { label: string; tone: Tone; hint: string }> = {
  both_updatable_synced: { label: "本体和汉化都有新版", tone: "neutral", hint: "本体和汉化会一起更新（先本体、后汉化）" },
  translation_lagging: { label: "汉化还没跟上", tone: "warning", hint: "本体出了新版，但汉化还是旧的，建议等汉化更新后再一起更新" },
  translation_only_update: { label: "只有汉化更新", tone: "neutral", hint: "模组本身已是最新，汉化出了新版" },
  base_only_update: { label: "有新版", tone: "neutral", hint: "可以直接更新" },
  direct_cn_warning: { label: "有新版，更新时核对中文", tone: "neutral", hint: "有新版本。这个模组可能把中文直接写进了原文件。这只是扫描时的初步判断，更新时管家会逐个文件再核对一次，真会丢中文才会停下来问你" },
  up_to_date: { label: "已是最新", tone: "neutral", hint: "本体和汉化都是最新" },
  untracked: { label: "不知道去哪查更新", tone: "neutral", hint: "这个模组没写更新地址，也没绑定来源" },
};

export const LOCALIZATION: Record<LocalizationMode, { label: string; tone: Tone; hint: string }> = {
  builtin_i18n: { label: "自带中文", tone: "neutral", hint: "作者自带中文翻译" },
  overlay_translation: { label: "已装汉化", tone: "neutral", hint: "中文来自单独下载的汉化文件" },
  standalone_translation_mod: { label: "汉化包", tone: "neutral", hint: "这是给别的模组用的汉化" },
  direct_content_cn: { label: "可能直改了中文", tone: "neutral", hint: "这个模组可能把中文直接写进了原文件。这只是扫描时的初步判断，更新时管家会逐个文件再核对一次，真会丢中文才会停下来问你" },
  native_cn: { label: "中文模组", tone: "neutral", hint: "作者原版就是中文" },
  untranslated: { label: "英文", tone: "neutral", hint: "还没有中文" },
};

export const TIER_ORDER: PriorityTier[] = ["framework", "expansion", "normal", "cosmetic"];

export const PRIORITY: Record<PriorityTier, { label: string; short: string; groupTitle: string; groupHint: string; tone: Tone }> = {
  framework: {
    label: "前置模组",
    short: "前置",
    groupTitle: "① 前置模组",
    groupHint: "很多模组都依赖它们，先更新这些",
    tone: "neutral",
  },
  expansion: {
    label: "大型扩展",
    short: "扩展",
    groupTitle: "② 大型扩展",
    groupHint: "SVE、东斯卡普、里村、阳莓村等，记得汉化一起更新",
    tone: "neutral",
  },
  normal: {
    label: "功能与 NPC",
    short: "常规",
    groupTitle: "③ 功能与 NPC",
    groupHint: "功能类模组和新村民",
    tone: "neutral",
  },
  cosmetic: {
    label: "美化",
    short: "美化",
    groupTitle: "④ 美化",
    groupHint: "家具、立绘、贴图，最后更新",
    tone: "neutral",
  },
};

export const TRANSLATION_KIND: Record<TranslationKind, string> = {
  nexus_overlay: "N 网汉化文件",
  standalone_mod: "独立的汉化模组",
  github_overlay: "GitHub 汉化文件",
  custom_url: "自定义链接",
};

/** N 网文件分类（API 原值是 MAIN / OPTIONAL 这类大写枚举，不直接给玩家看） */
const NEXUS_FILE_CATEGORY: Record<string, string> = {
  MAIN: "主文件",
  UPDATE: "更新补丁",
  OPTIONAL: "可选文件",
  OLD_VERSION: "旧版本",
  MISCELLANEOUS: "其他",
  ARCHIVED: "已归档",
  DELETED: "已删除",
};
export const nexusFileCategoryLabel = (c: string | null | undefined) => NEXUS_FILE_CATEGORY[(c ?? "").trim().toUpperCase().replace(/[\s-]+/g, "_")] ?? "其他";

export const SOURCE_TYPE: Record<SourceType, string> = {
  nexus: "Nexus",
  github: "GitHub",
  moddrop: "ModDrop",
  curseforge: "CurseForge",
  custom: "自定义",
};

export const STAGE_ROLE: Record<StagingRole, { label: string; step: string; tone: Tone; order: number }> = {
  base_update: { label: "模组更新", step: "①", tone: "neutral", order: 1 },
  standalone_translation: { label: "汉化模组", step: "②", tone: "neutral", order: 2 },
  overlay_translation: { label: "汉化文件", step: "③", tone: "neutral", order: 3 },
  mixed_bundle: { label: "整合包", step: "④", tone: "neutral", order: 4 },
  new_mod: { label: "新模组", step: "⑤", tone: "neutral", order: 5 },
  portraiture_pack: { label: "Portraiture 立绘包", step: "⑥", tone: "accent", order: 6 },
  unknown: { label: "认不出来", step: "?", tone: "danger", order: 7 },
};

export const STAGE_STATUS: Record<StagingItem["status"], { label: string; tone: Tone }> = {
  ready: { label: "可以装", tone: "accent" },
  needs_review: { label: "需要你确认", tone: "warning" },
  installed: { label: "已装好", tone: "neutral" },
  error: { label: "有问题", tone: "danger" },
};

export const I18N_STRATEGY: Record<I18nStrategy, { label: string; hint: string }> = {
  merge_missing: { label: "保留已有中文，只补新内容（推荐）", hint: "你已有的中文一个字都不动，新版新增的文字补进来" },
  prefer_vault: { label: "以旧中文为准", hint: "有冲突时用里程碑快照里的旧中文" },
  keep_new: { label: "完全用新版文件", hint: "直接用新压缩包里的翻译文件，可能变回英文" },
};

export const ENGINE: Record<TranslateI18nRequest["engine"], string> = {
  auto: "自动选择",
  openai_compatible: "AI 翻译（需在设置里配置）",
  ollama: "本机 AI（Ollama）",
  mymemory: "免费翻译（有每日额度）",
};

export const TRANSLATE_MODE: Record<TranslateI18nRequest["mode"], string> = {
  fill_missing: "只翻没有中文的",
  refresh_changed: "英文改过的也重新翻",
};

export const JOB_TYPE: Record<JobRecord["job_type"], { label: string; tone: Tone }> = {
  install: { label: "安装", tone: "neutral" },
  toggle: { label: "启用/停用", tone: "neutral" },
  move_category: { label: "移动分类", tone: "neutral" },
  uninstall: { label: "卸载", tone: "neutral" },
  restore_trash: { label: "从回收站找回", tone: "neutral" },
  switch_profile: { label: "切换方案", tone: "neutral" },
  translate: { label: "机器翻译", tone: "neutral" },
  rollback: { label: "撤销", tone: "neutral" },
  bisect: { label: "闪退排查", tone: "neutral" },
  bisect_restore: { label: "排查结束恢复", tone: "neutral" },
};

export const JOB_STATUS: Record<JobRecord["status"], { label: string; tone: Tone }> = {
  completed: { label: "已完成", tone: "neutral" },
  partial: { label: "部分成功", tone: "warning" },
  rolled_back: { label: "已撤销", tone: "neutral" },
  failed: { label: "失败", tone: "danger" },
};

export const ISSUE_TYPE: Record<DependencyIssue["issue_type"], { label: string; tone: Tone; hint: string }> = {
  missing_required: { label: "缺少前置", tone: "danger", hint: "它依赖的模组没装，进游戏后不会生效" },
  disabled_required: { label: "前置被停用", tone: "danger", hint: "它依赖的模组装了但被停用了" },
  outdated_dep: { label: "前置太旧", tone: "warning", hint: "它依赖的模组版本太低，需要更新" },
  duplicate_unique_id: { label: "装重复了", tone: "danger", hint: "同一个模组装了两份，游戏会拒绝加载" },
  broken_manifest: { label: "文件损坏", tone: "danger", hint: "模组的说明文件（manifest.json）坏了或不完整" },
  unmet_minimum_api: { label: "SMAPI 太旧", tone: "warning", hint: "这个模组需要更新版本的 SMAPI" },
  orphan_translation: { label: "多余的汉化", tone: "neutral", hint: "汉化包对应的模组已经不在了" },
};

export const EVENT_LABEL: Record<AppEventType, string> = {
  scan_progress: "扫描模组",
  discover_progress: "找汉化",
  download_progress: "下载",
  staging_updated: "待安装",
  install_progress: "安装",
  translate_progress: "机器翻译",
  nxm_received: "收到 N 网下载",
  profile_switched: "切换方案",
  smapi_launch_update: "游戏启动",
  game_status_changed: "游戏状态",
  npc_looks_updated: "角色换装",
  app_update_progress: "管家更新",
  save_guard_updated: "进存档保护",
};

export const ERROR_HINT: Record<string, string> = {
  GAME_RUNNING: "游戏还开着。先退出星露谷，再来改模组。",
  NOT_FOUND: "要找的东西不见了，可能已经被删掉或挪走了。刷新一下再试。",
  INVALID_INPUT: "填写的内容有误，检查一下再试。",
  PATH_TRAVERSAL: "这个压缩包里有不安全的路径，为了保护电脑已拒绝解压。",
  DIRECT_CN_GUARD: "这个模组的汉化是直接改在原文件里的，更新会把中文覆盖掉。确认要继续的话，请勾选「允许覆盖」。",
  NEXUS_KEY_REQUIRED: "需要先在「设置」里填 N 网账号的 API Key。",
  NEXUS_DENIED: "N 网拒绝了请求，检查一下 API Key，或者稍后再试。",
  PREMIUM_REQUIRED: "N 网免费账号不能直接下载。可以点「去 N 网下载」，在网页上点「Mod Manager Download」，下载好会自动回到这里。",
  UNSUPPORTED_PLATFORM: "这个功能只在 Windows 上能用。",
  ARCHIVE_ERROR: "压缩包打不开，可能下载不完整；如果是 .7z / .rar，请在「设置」里配置 7-Zip。",
  NETWORK_ERROR: "网络连不上。检查一下网络或代理，再试一次。",
  IO_ERROR: "读写文件失败，检查一下文件夹权限或磁盘空间。",
  DB_ERROR: "本地记录文件读写失败，重启软件通常能解决。",
  INTERNAL_ERROR: "软件内部出了点问题，重试一下；还不行请到「设置」里打开数据文件夹反馈。",
  IPC_ERROR: "软件内部通信失败，重启软件试试。",
  NOT_DESKTOP: "请在桌面版里打开本软件。",
  APP_UPDATE_RATE_LIMITED: "GitHub 访问太频繁暂时受限，稍后再试，或直接打开下载页手动下载。",
  APP_UPDATE_DIR_NOT_WRITABLE: "管家所在的文件夹没有写入权限，请把管家文件夹移到普通盘符目录，或打开下载页手动下载。",
  APP_UPDATE_DIGEST_MISSING: "发布包缺少校验信息，为安全起见请打开下载页手动查看。",
  APP_UPDATE_CHECKSUM_MISMATCH: "下载的安装包校验未通过，已自动删除损坏文件，请重新下载或打开下载页。",
  APP_UPDATE_CANCELLED: "已取消下载新版管家。",
  APP_UPDATE_NOT_AVAILABLE: "当前已经是最新版本的管家。",
  APP_UPDATE_BACKUP_MISSING: "找不到上一版程序或升级前的数据备份，为保护数据已取消回退。",
};

/** SMAPI 官方兼容状态（smapi.io 兼容列表，以 SMAPI 源码 ModCompatibilityStatus 为准） */
export const COMPAT_STATUS: Record<CompatStatus, { label: string; short: string; tone: Tone; hint: string }> = {
  ok: { label: "兼容", short: "兼容", tone: "neutral", hint: "官方兼容列表：最新版可以正常使用" },
  optional: { label: "用可选版本", short: "可选版", tone: "neutral", hint: "要下载作者页面上的「可选文件」版本才兼容" },
  workaround: { label: "需要变通", short: "需变通", tone: "warning", hint: "直接用会出问题，需要按说明处理或换用别的模组" },
  unofficial: { label: "有非官方修复版", short: "有修复版", tone: "warning", hint: "作者没更新，但有网友做的非官方修复版" },
  broken: { label: "已损坏", short: "已损坏", tone: "danger", hint: "游戏更新后不能用了，作者还没修" },
  abandoned: { label: "已停更", short: "已停更", tone: "danger", hint: "作者不再维护，建议删掉或换用别的模组" },
  obsolete: { label: "已过时", short: "已过时", tone: "danger", hint: "游戏或别的模组已自带这个功能，建议删掉" },
  unknown: { label: "没有记录", short: "无记录", tone: "neutral", hint: "官方兼容列表里没有它的记录" },
};

/** 兼容状态是否值得在列表里提醒玩家 */
export const compatNeedsAttention = (s: CompatStatus | null | undefined) =>
  s === "broken" || s === "abandoned" || s === "obsolete" || s === "workaround" || s === "unofficial";

/** 日志医生修法按钮的文字 */
export const LOG_FIX: Record<LogFixKind, string> = {
  enable_dependency: "启用前置",
  install_dependency: "去装前置",
  update_mod: "去更新",
  update_smapi: "下载新版 SMAPI",
  update_game: "更新游戏",
  disable_duplicate: "看看是哪两份",
  disable_conflict: "停用其中一个",
  open_config: "打开设置",
  view_compat: "看兼容状态",
  reinstall_mod: "重新下载",
  remove_mod: "卸载它",
  open_mod: "打开这个模组",
};
