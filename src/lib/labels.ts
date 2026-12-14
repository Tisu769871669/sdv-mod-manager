/** 枚举 → 中文标签 & 语义色调 */
import type {
  AppEventType,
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

export type Tone = "pine" | "amber" | "clay" | "mist" | "stone" | "plum";

export const DUAL_TRACK: Record<DualTrackStatus, { label: string; tone: Tone; hint: string }> = {
  both_updatable_synced: { label: "双轨同步", tone: "pine", hint: "本体与汉化都已更新，可成对安装（先本体后汉化）" },
  translation_lagging: { label: "汉化滞后", tone: "amber", hint: "本体已更新，但汉化源仍停留在旧版本，建议暂缓" },
  translation_only_update: { label: "仅汉化可更", tone: "mist", hint: "本体已是最新，配对的汉化有新版" },
  base_only_update: { label: "可更新", tone: "pine", hint: "内置汉化或纯英文 Mod，可直接更新本体" },
  direct_cn_warning: { label: "直改高危", tone: "clay", hint: "直接修改 content.json 的汉化，上游更新会覆盖中文" },
  up_to_date: { label: "已最新", tone: "stone", hint: "本体与汉化均为最新" },
  untracked: { label: "未追踪", tone: "stone", hint: "无有效 UpdateKey 且未绑定来源" },
};

export const LOCALIZATION: Record<LocalizationMode, { label: string; tone: Tone; hint: string }> = {
  builtin_i18n: { label: "内置汉化", tone: "pine", hint: "作者自带 i18n/zh*.json" },
  overlay_translation: { label: "覆盖汉化", tone: "amber", hint: "i18n/zh*.json 来自外部汉化包覆盖" },
  standalone_translation_mod: { label: "独立汉化", tone: "mist", hint: "汉化是另一个拥有独立 UniqueID 的 Mod" },
  direct_content_cn: { label: "直改高危", tone: "clay", hint: "content.json / manifest.json 被直接改为中文" },
  native_cn: { label: "中文原生", tone: "plum", hint: "作者原版即为中文" },
  untranslated: { label: "无汉化", tone: "stone", hint: "纯英文，无中文资源" },
};

export const TIER_ORDER: PriorityTier[] = ["framework", "expansion", "normal", "cosmetic"];

export const PRIORITY: Record<PriorityTier, { label: string; short: string; groupTitle: string; groupHint: string; tone: Tone }> = {
  framework: {
    label: "核心前置",
    short: "前置",
    groupTitle: "① 核心前置与框架",
    groupHint: "SMAPI 框架 / Content Patcher / SpaceCore 等，必须最先更新",
    tone: "mist",
  },
  expansion: {
    label: "大型扩展",
    short: "扩展",
    groupTitle: "② 大型扩展",
    groupHint: "SVE / 东斯卡普 / 里村 / 阳莓村，多组件套件，注意配套汉化",
    tone: "plum",
  },
  normal: {
    label: "常规功能",
    short: "常规",
    groupTitle: "③ 常规功能与 NPC",
    groupHint: "功能性 Mod 与 NPC 内容包",
    tone: "pine",
  },
  cosmetic: {
    label: "美化外观",
    short: "美化",
    groupTitle: "④ 美化与外观",
    groupHint: "家具、肖像、贴图等，最后更新",
    tone: "amber",
  },
};

export const TRANSLATION_KIND: Record<TranslationKind, string> = {
  nexus_overlay: "Nexus 覆盖汉化",
  standalone_mod: "独立汉化 Mod",
  github_overlay: "GitHub 覆盖汉化",
  custom_url: "自定义链接",
};

export const SOURCE_TYPE: Record<SourceType, string> = {
  nexus: "Nexus",
  github: "GitHub",
  moddrop: "ModDrop",
  curseforge: "CurseForge",
  custom: "自定义",
};

export const STAGE_ROLE: Record<StagingRole, { label: string; step: string; tone: Tone; order: number }> = {
  base_update: { label: "本体更新", step: "①", tone: "pine", order: 1 },
  standalone_translation: { label: "独立汉化", step: "②", tone: "mist", order: 2 },
  overlay_translation: { label: "覆盖汉化", step: "③", tone: "amber", order: 3 },
  mixed_bundle: { label: "混合整合包", step: "④", tone: "plum", order: 4 },
  new_mod: { label: "新 Mod", step: "⑤", tone: "stone", order: 5 },
  unknown: { label: "待识别", step: "?", tone: "clay", order: 6 },
};

export const STAGE_STATUS: Record<StagingItem["status"], { label: string; tone: Tone }> = {
  ready: { label: "就绪", tone: "pine" },
  needs_review: { label: "待确认", tone: "amber" },
  installed: { label: "已安装", tone: "stone" },
  error: { label: "错误", tone: "clay" },
};

export const I18N_STRATEGY: Record<I18nStrategy, { label: string; hint: string }> = {
  merge_missing: { label: "合并补缺（推荐）", hint: "保留全部已有中文，仅为新增键补入新版内容" },
  prefer_vault: { label: "旧译优先", hint: "冲突时以 Vault 快照中的旧译文为准" },
  keep_new: { label: "完全采用新版", hint: "完全使用新版压缩包内的 i18n 文件" },
};

export const ENGINE: Record<TranslateI18nRequest["engine"], string> = {
  auto: "自动选择",
  openai_compatible: "OpenAI 兼容 LLM",
  ollama: "本地 Ollama",
  mymemory: "MyMemory 免费接口",
};

export const TRANSLATE_MODE: Record<TranslateI18nRequest["mode"], string> = {
  fill_missing: "仅补缺失键",
  refresh_changed: "含英文变更重翻",
};

export const JOB_TYPE: Record<JobRecord["job_type"], { label: string; tone: Tone }> = {
  install: { label: "事务安装", tone: "pine" },
  toggle: { label: "启用/禁用", tone: "mist" },
  move_category: { label: "移动分类", tone: "plum" },
  uninstall: { label: "软卸载", tone: "clay" },
  restore_trash: { label: "回收站还原", tone: "amber" },
  switch_profile: { label: "切换预设", tone: "pine" },
  translate: { label: "机翻补全", tone: "mist" },
  rollback: { label: "回滚", tone: "stone" },
};

export const JOB_STATUS: Record<JobRecord["status"], { label: string; tone: Tone }> = {
  completed: { label: "已完成", tone: "pine" },
  partial: { label: "部分成功", tone: "amber" },
  rolled_back: { label: "已回滚", tone: "stone" },
  failed: { label: "失败", tone: "clay" },
};

export const ISSUE_TYPE: Record<DependencyIssue["issue_type"], { label: string; tone: Tone; hint: string }> = {
  missing_required: { label: "缺失必需前置", tone: "clay", hint: "必需前置未安装，Mod 将被 SMAPI 跳过" },
  disabled_required: { label: "前置已禁用", tone: "clay", hint: "必需前置存在但被 . 前缀禁用" },
  outdated_dep: { label: "前置版本过低", tone: "amber", hint: "前置已安装但低于 MinimumVersion" },
  duplicate_unique_id: { label: "重复 UniqueID", tone: "clay", hint: "同一 UniqueID 出现多次，SMAPI 会拒绝加载" },
  broken_manifest: { label: "损坏 manifest", tone: "clay", hint: "manifest.json 无法解析或缺字段" },
  unmet_minimum_api: { label: "SMAPI 版本不足", tone: "amber", hint: "MinimumApiVersion 高于已安装 SMAPI" },
  orphan_translation: { label: "孤儿汉化", tone: "plum", hint: "汉化包的本体 Mod 已缺失" },
};

export const EVENT_LABEL: Record<AppEventType, string> = {
  scan_progress: "极速扫描",
  discover_progress: "汉化发现",
  download_progress: "下载",
  staging_updated: "暂存台",
  install_progress: "事务安装",
  translate_progress: "机翻补全",
  nxm_received: "nxm:// 接收",
  profile_switched: "切换预设",
  smapi_launch_update: "SMAPI 启动",
  game_status_changed: "游戏状态",
};

export const ERROR_HINT: Record<string, string> = {
  GAME_RUNNING: "星露谷 / SMAPI 正在运行，请先退出游戏再修改 Mods。",
  NOT_FOUND: "目标不存在，可能已被删除或移动，请刷新后重试。",
  INVALID_INPUT: "参数校验失败，请检查输入。",
  PATH_TRAVERSAL: "压缩包含非法路径（Zip Slip），已拒绝解压。",
  DIRECT_CN_GUARD: "高危直改汉化受保护，需勾选「允许覆盖直改汉化」。",
  NEXUS_KEY_REQUIRED: "需要先在便携设置中填写 Nexus API Key。",
  NEXUS_DENIED: "Nexus 拒绝了请求，请检查 API Key 或稍后重试。",
  PREMIUM_REQUIRED: "Nexus 免费账户无法直链下载，请改用 nxm:// 手动下载流程。",
  UNSUPPORTED_PLATFORM: "该功能仅在 Windows 平台可用。",
  ARCHIVE_ERROR: "压缩包读取失败，请确认文件完整或已配置 7-Zip。",
  NETWORK_ERROR: "网络请求失败，请检查代理或网络连接。",
  IO_ERROR: "磁盘读写失败，请检查权限或磁盘空间。",
  DB_ERROR: "本地数据库读写失败。",
  INTERNAL_ERROR: "内部错误。",
  IPC_ERROR: "与 Rust 后端通信失败。",
};
