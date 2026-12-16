// 浏览器预览 Mock 后端 · V1.5（存档安全提醒 / 版本变化拦截 / 从存档启动 / 汉化总览 / 嵌套父子停用）
// 只在开发模式的 mock 里使用；按 docs/IPC_CONTRACT.md「O. V1.5」实现纯计算部分，状态与命令注册在 mock-backend.ts。
import type {
  LocalizationOverviewGroup,
  LocalizationOverviewKind,
  LocalizationOverviewResponse,
  LocalizationOverviewSuiteItem,
  ModComponent,
  ModProfile,
  ModSuite,
  SaveContentCategory,
  SaveContentEntry,
  SaveContentRiskItem,
  SaveGameInfo,
  SaveProfileMismatchNotice,
  VersionAffectedMod,
  VersionChangeCheck,
} from "./ipc-types";
import type { SuiteSeed } from "./mock-seed";
import * as Stress from "./mock-stress";

const CP = "Pathoschild.ContentPatcher";

/**
 * F5-2 演示：父模组停用（`.AnimalHusbandryMod`）后，嵌在它目录里的子模组仍是启用名，但 SMAPI 不会加载它。
 * 子模组的 rel_path 跟着父目录改名（见 syncNestedPaths）。
 */
export const V15_SEEDS: SuiteSeed[] = [
  {
    name: "Animal Husbandry Mod", cat: "[1]功能性", author: "Digus", ver: "1.17.4", tier: "normal", loc: "builtin_i18n", nexus: "1538", load: 160,
    comps: [{ id: "DIGUS.ANIMALHUSBANDRYMOD", folder: "AnimalHusbandryMod", kb: 1800, config: true, i18n: 60, zh: "full", enabled: false }],
  },
  {
    name: "AHM Extra Treats", cat: "[1]功能性", author: "Digus", ver: "1.2.0", tier: "normal", loc: "untranslated", load: 20,
    comps: [{ id: "Digus.AHMExtraTreats", folder: "AnimalHusbandryMod/[CP] AHM Extra Treats", kb: 240, i18n: 18, zh: "none", cp: CP, rawKeys: [] }],
  },
];

const LABEL: Record<SaveContentCategory, string> = {
  items: "物品",
  locations: "地点",
  npcs: "角色",
  buildings: "建筑",
  crops: "作物或果树",
  farms: "农场类型",
  other: "其他",
};
const e = (category: SaveContentCategory, count: number, summary_zh: string, examples: string[] = []): SaveContentEntry => ({
  category,
  label_zh: LABEL[category],
  count,
  summary_zh,
  examples,
});

/** 按套件显示名登记「会往存档里加东西」的依据（真实后端由 CP EditData 新增键、物品框架内容包、角色图鉴等判定） */
const SAVE_CONTENT: Record<string, SaveContentEntry[]> = {
  "Stardew Valley Expanded": [
    e("npcs", 27, "新增角色：克莱尔、马洛、苏菲亚 等 27 人", ["克莱尔", "马洛", "苏菲亚", "维克托", "奥莉维亚"]),
    e("items", 412, "新增 412 种物品"),
    e("locations", 92, "新增地点 92 处", ["格兰德瓦尔市", "仙女泉", "西林地"]),
    e("crops", 14, "新增 14 种作物或果树"),
  ],
  "Grandpa's Farm": [e("farms", 1, "新增 1 种农场类型", ["爷爷的农场"])],
  "Frontier Farm": [e("farms", 1, "新增 1 种农场类型", ["边境农场"])],
  "Immersive Farm 2 Remastered": [e("farms", 1, "新增 1 种农场类型", ["沉浸式农场 2"])],
  "Lumisteria Mountain Farm": [e("farms", 1, "新增 1 种农场类型", ["山间农场"])],
  "East Scarp": [
    e("npcs", 9, "新增角色：贝蒂、伊莎贝拉 等 9 人", ["贝蒂", "伊莎贝拉"]),
    e("locations", 14, "新增地点 14 处"),
    e("items", 36, "新增 36 种物品"),
  ],
  "Lurking in the Dark": [e("locations", 3, "新增地点 3 处"), e("items", 12, "新增 12 种物品")],
  "Sophia - East Scarp NPC": [e("npcs", 1, "新增角色：苏菲亚", ["苏菲亚"])],
  "Juliet and Jessie the Joja Joke": [e("npcs", 2, "新增角色：朱丽叶、杰西", ["朱丽叶", "杰西"]), e("buildings", 1, "新增 1 种建筑")],
  "Ridgeside Village": [
    e("npcs", 58, "新增角色：弗洛尔、科琳、吉奥 等 58 人", ["弗洛尔", "科琳", "吉奥", "凯希", "崔妮"]),
    e("items", 232, "新增 232 种物品"),
    e("locations", 86, "新增地点 86 处"),
  ],
  "RSV 绯红节庆扩展": [e("items", 18, "新增 18 种物品")],
  "Sunberry Village": [
    e("npcs", 12, "新增角色：阿里、伊丽莎 等 12 人", ["阿里", "伊丽莎"]),
    e("locations", 21, "新增地点 21 处"),
    e("items", 140, "新增 140 种物品"),
    e("crops", 6, "新增 6 种作物或果树"),
  ],
  "Atelier Cauldron": [e("items", 64, "新增 64 种物品"), e("buildings", 1, "新增 1 种建筑", ["炼金工坊"])],
  "Wildflour's Atelier Goods": [e("items", 180, "新增 180 种物品"), e("crops", 9, "新增 9 种作物或果树")],
  "Dynamic Game Assets 物品包": [e("items", 26, "新增 26 种物品")],
  "Animal Husbandry Mod": [e("items", 31, "新增 31 种物品"), e("other", 3, "新增 3 种农场动物或宠物")],
};

const STRESS_SAVE_CONTENT: Record<string, SaveContentEntry[]> = {
  [`[CP]${Stress.NO_SPACE}`]: [
    e("items", 9999, `新增 9999 种物品：${Stress.NO_SPACE}`, [Stress.NO_SPACE, Stress.LONG_ZH]),
    e("locations", 120, `新增地点 120 处，${Stress.LONG_ZH}`),
    e("other", 1, Stress.NO_SPACE),
  ],
  [Stress.LONG_ZH]: [e("npcs", 88, `新增角色：${Stress.LONG_ZH} 等 88 人`, [Stress.LONG_ZH]), e("farms", 1, "新增 1 种农场类型", [Stress.LONG_ZH])],
};

export function saveContentFor(name: string): SaveContentEntry[] {
  const t = SAVE_CONTENT[name] ?? (Stress.stressEnabled() ? STRESS_SAVE_CONTENT[name] : undefined);
  return t ? t.map((x) => ({ ...x, examples: [...x.examples] })) : [];
}

/**
 * F5-2：子组件 rel_path 中的父目录跟随父组件当前的目录名（父模组被停用时加了 `.` 前缀），
 * 并据此算出只用于显示的 parent_disabled / disabled_parent_name。
 */
export function syncNestedPaths(suites: ModSuite[]) {
  const owner = new Map<string, { comp: ModComponent; suite: ModSuite }>();
  const undot = (p: string) =>
    p
      .split("/")
      .map((x) => x.replace(/^\./, ""))
      .join("/");
  for (const s of suites) for (const c of s.components) owner.set(undot(c.rel_path), { comp: c, suite: s });
  for (const s of suites) {
    for (const c of s.components) {
      const parts = c.rel_path.split("/");
      let parentName: string | null = null;
      for (let i = 1; i < parts.length - 1; i++) {
        const hit = owner.get(undot(parts.slice(0, i + 1).join("/")));
        if (hit && hit.comp !== c) parts[i] = hit.comp.folder_name;
        if (parts[i].startsWith(".") && parentName === null) parentName = hit && hit.comp !== c ? hit.suite.display_name : parts[i].replace(/^\./, "");
      }
      c.rel_path = parts.join("/");
      c.parent_disabled = parentName !== null;
      c.disabled_parent_name = parentName;
    }
    const loadable = s.components.some((c) => c.enabled && !c.parent_disabled);
    const hidden = s.components.find((c) => c.enabled && c.parent_disabled);
    s.parent_disabled = !loadable && !!hidden;
    s.disabled_parent_name = s.parent_disabled ? (hidden?.disabled_parent_name ?? null) : null;
  }
}

/** 停用计数口径：已停用，或随父模组停用 */
export const countsAsDisabled = (s: ModSuite) => s.enabled_state === "disabled" || !!s.parent_disabled;

/**
 * F1：把「要停用的组件」和「连带失效的下游组件」换算成存档内容风险清单。
 * 只算现在真正在加载的（已启用、且没有随父模组停用）套件。
 */
export function saveRisks(
  suites: ModSuite[],
  direct: ModComponent[],
  cascade: { unique_id: string; via_dependency_id: string }[],
): SaveContentRiskItem[] {
  const suiteOf = new Map<ModComponent, ModSuite>();
  const byId = new Map<string, ModSuite>();
  for (const s of suites)
    for (const c of s.components) {
      suiteOf.set(c, s);
      if (!byId.has(c.unique_id) || c.enabled) byId.set(c.unique_id, s);
    }
  const out = new Map<string, SaveContentRiskItem>();
  const add = (s: ModSuite | undefined, kind: "direct" | "cascade", via: string | null) => {
    if (!s || !s.adds_to_save || out.has(s.suite_key)) return;
    if (!s.components.some((c) => c.enabled && !c.parent_disabled)) return;
    out.set(s.suite_key, {
      suite_key: s.suite_key,
      display_name: s.display_name,
      category: s.category,
      reason_kind: kind,
      via_suite_name: via,
      save_content: (s.save_content ?? []).map((x) => ({ ...x, examples: [...x.examples] })),
    });
  };
  for (const c of direct) if (c.enabled && !c.parent_disabled) add(suiteOf.get(c), "direct", null);
  for (const d of cascade) add(byId.get(d.unique_id), "cascade", byId.get(d.via_dependency_id)?.display_name ?? d.via_dependency_id);
  return [...out.values()];
}

export function boundSaveOf(profiles: ModProfile[], activeId: string | null, saves: SaveGameInfo[]) {
  const ap = profiles.find((p) => p.id === activeId);
  const folder = ap?.bound_save_folder ?? null;
  return {
    active_bound_save_folder: folder,
    active_bound_save_farm_name: folder ? (saves.find((s) => s.folder_name === folder)?.farm_name ?? null) : null,
  };
}

// ─────────────────────────── F2 版本变化 ───────────────────────────

export type VersionScenario = "game_only" | "smapi_only" | "both" | "unknown";

export function buildVersionChange(kind: VersionScenario, suites: ModSuite[]): VersionChangeCheck {
  const enabled = suites.filter((s) => s.enabled_state !== "disabled");
  const find = (name: string) => enabled.find((s) => s.display_name === name);
  const mod = (s: ModSuite | undefined, reason_kind: string, reason_zh: string, required: string | null): VersionAffectedMod[] =>
    s ? [{ suite_key: s.suite_key, display_name: s.display_name, installed_version: s.installed_version, enabled_state: s.enabled_state, reason_kind, required_version: required, reason_zh, has_update: s.has_base_update }] : [];
  const compat = enabled
    .filter((s) => s.compat?.is_problem || s.compat?.status === "unofficial")
    .slice(0, 4)
    .flatMap((s) =>
      mod(
        s,
        s.compat?.status === "unofficial" ? "compat_unofficial" : "compat_broken",
        s.compat?.status === "unofficial" ? "兼容列表说当前版本有问题，可以去更新页换成网友做的修复版" : "兼容列表说它在新版本里不能用了，建议先停用或等作者更新",
        null,
      ),
    );
  const unmetApi = [
    ...mod(find("Calcifer"), "unmet_api", "要求 SMAPI 4.6.0 或更高，现在装的是 4.5.2", "4.6.0"),
    ...(Stress.stressEnabled() ? mod(find(`[CP]${Stress.NO_SPACE}`), "unmet_api", `要求 SMAPI 10.20.30 或更高：${Stress.NO_SPACE}`, "10.20.30") : []),
  ];
  const unmetGame = kind === "smapi_only" ? [] : mod(find("Better Crafting"), "unmet_game", "要求星露谷 1.6.16 或更高，现在是 1.6.15", "1.6.16");
  const base = { unmet_api_mods: unmetApi, unmet_game_mods: unmetGame, compat_problem_mods: compat };
  switch (kind) {
    case "smapi_only":
      return {
        ...base, game_changed: false, smapi_changed: true, old_game_version: "1.6.15", new_game_version: "1.6.15", old_smapi_version: "4.5.1", new_smapi_version: "4.5.2",
        smapi_lagging_behind_game: false, summary_zh: "SMAPI 从 4.5.1 更新到了 4.5.2",
        advice_zh: ["SMAPI 更新后，少数老模组可能读不出来。", "建议先备份全部存档再启动，进游戏后留意一下报错。"],
      };
    case "both":
      return {
        ...base, game_changed: true, smapi_changed: true, old_game_version: "1.6.14", new_game_version: "1.6.15", old_smapi_version: "4.5.1", new_smapi_version: "4.5.2",
        smapi_lagging_behind_game: false, summary_zh: "星露谷从 1.6.14 更新到了 1.6.15，SMAPI 也从 4.5.1 更新到了 4.5.2",
        advice_zh: ["游戏和 SMAPI 都更新过，大部分模组没问题，但下面这些可能需要更新。", "建议先去检查模组更新，或者先备份全部存档再试着启动。"],
      };
    case "unknown":
      return {
        ...base, game_changed: true, smapi_changed: false, old_game_version: null, new_game_version: null, old_smapi_version: "4.5.2", new_smapi_version: "4.5.2",
        smapi_lagging_behind_game: true, summary_zh: "检测到游戏文件变了",
        advice_zh: ["游戏文件和上次启动时不一样了，可能是 Steam 自动更新了游戏。", "建议先去检查 SMAPI 和模组更新，或者先备份全部存档再试着启动。"],
      };
    default:
      return {
        ...base, game_changed: true, smapi_changed: false, old_game_version: "1.6.14", new_game_version: "1.6.15", old_smapi_version: "4.5.2", new_smapi_version: "4.5.2",
        smapi_lagging_behind_game: true, summary_zh: "星露谷从 1.6.14 更新到了 1.6.15，但 SMAPI 还是 4.5.2",
        advice_zh: ["游戏本体刚更新过，SMAPI 还没跟着更新，直接开玩可能会闪退或进不去。", "建议先去检查 SMAPI 和模组更新，或者先备份全部存档再试着启动。"],
      };
  }
}

// ─────────────────────────── F3 存档-方案不一致 ───────────────────────────

export function buildMismatch(save: SaveGameInfo, played: ModProfile | null, profiles: ModProfile[], via: "smapi_log" | "save_mtime" = "smapi_log"): SaveProfileMismatchNotice | null {
  const bound = profiles.filter((p) => p.bound_save_folder === save.folder_name);
  if (bound.length === 0) return null;
  if (played && bound.some((p) => p.id === played.id)) return null;
  const playedName = played?.name ?? "没选方案的模组组合";
  const boundNames = bound.map((p) => p.name);
  return {
    save_folder: save.folder_name,
    farm_name: save.farm_name,
    farmer_name: save.farmer_name,
    played_profile_id: played?.id ?? null,
    played_profile_name: playedName,
    bound_profile_ids: bound.map((p) => p.id),
    bound_profile_names: boundNames,
    detected_via: via,
    recorded_at: new Date().toISOString(),
    // 与后端 crash.rs 一致：多个绑定方案用「 / 」连接；当时没选方案时换一种说法
    message_zh: played
      ? `上次你用「${playedName}」玩了绑定「${boundNames.join(" / ")}」的存档「${save.farm_name}」`
      : `上次你在未选玩法方案的情况下，玩了绑定「${boundNames.join(" / ")}」的存档「${save.farm_name}」`,
  };
}

// ─────────────────────────── F4 汉化总览 ───────────────────────────

const GROUPS: { kind: LocalizationOverviewKind; title_zh: string; description_zh: string }[] = [
  { kind: "builtin_i18n", title_zh: "作者自带中文", description_zh: "模组包里本来就带了中文，更新模组时会自动带上中文。" },
  { kind: "native_cn", title_zh: "国人原创或本来就是中文", description_zh: "作者写的就是中文，不需要另外汉化。" },
  { kind: "overlay_paired", title_zh: "外部汉化，已登记来源", description_zh: "中文是另外下载装上去的，已经记下是从哪下的，模组更新后管家会提醒你重装汉化。" },
  { kind: "overlay_unpaired", title_zh: "外部汉化，还没登记来源", description_zh: "中文是另外下载装上去的，但管家还不知道是从哪下的，模组一更新中文可能就没了。" },
  { kind: "standalone_translation_mod", title_zh: "独立的汉化模组", description_zh: "单独装的一个汉化模组，给别的模组提供中文，随它自己更新。" },
  { kind: "direct_content_cn", title_zh: "直接改了中文", description_zh: "中文被直接写进了模组的内容文件，模组更新时要小心别把中文冲掉。" },
  { kind: "no_text", title_zh: "没有文字的模组", description_zh: "前置框架、纯功能或纯贴图美化，没有需要翻译的文字。" },
  { kind: "untranslated_with_text", title_zh: "有文字但没有中文", description_zh: "含有英文文字，还没有中文，可以用管家的补翻功能翻成中文。" },
];

function hasPlayerText(s: ModSuite, hash: (x: string) => number): boolean {
  if (s.components.some((c) => c.has_i18n_default)) return true;
  if (s.priority_tier === "framework" || s.priority_tier === "cosmetic") return false;
  // CP 内容包：有一部分把英文直接写在内容文件里
  return s.components.some((c) => c.dependencies.some((d) => d.is_content_pack_for && d.unique_id === CP)) && hash(s.suite_key) % 3 === 0;
}

export function buildLocalizationOverview(suites: ModSuite[], pairingsCount: number, builtinExcluded: number, hash: (x: string) => number): LocalizationOverviewResponse {
  const counted = suites.filter((s) => !s.is_builtin && !s.components.every((c) => c.unique_id.toLowerCase().startsWith("smapi.")));
  const buckets = new Map<LocalizationOverviewKind, LocalizationOverviewSuiteItem[]>(GROUPS.map((g) => [g.kind, []]));
  for (const s of counted) {
    const i18n = s.components.some((c) => c.has_i18n_default);
    let kind: LocalizationOverviewKind;
    let note = "";
    switch (s.localization_mode) {
      case "builtin_i18n":
        kind = "builtin_i18n";
        note = s.missing_zh_keys > 0 ? `自带中文，还缺 ${s.missing_zh_keys} 条` : "自带完整中文";
        break;
      case "native_cn":
        kind = "native_cn";
        note = "作者写的就是中文";
        break;
      case "overlay_translation":
        kind = s.translation_pairings.length > 0 ? "overlay_paired" : "overlay_unpaired";
        note = s.translation_pairings.length > 0 ? `汉化来自「${s.translation_pairings[0].translation_name ?? "已登记的来源"}」` : "还不知道汉化是从哪下的";
        break;
      case "standalone_translation_mod":
        kind = "standalone_translation_mod";
        note = "单独的汉化模组";
        break;
      case "direct_content_cn":
        kind = "direct_content_cn";
        note = "中文写在内容文件里";
        break;
      default:
        if (hasPlayerText(s, hash)) {
          kind = "untranslated_with_text";
          note = i18n ? `含 ${s.missing_zh_keys || "若干"} 条英文词条，可以直接去补翻` : "英文写在内容文件里，没有单独的词典文件";
        } else {
          kind = "no_text";
          note = s.priority_tier === "framework" ? "前置框架" : s.priority_tier === "cosmetic" ? "纯贴图美化" : "纯功能，没有文字";
        }
    }
    buckets.get(kind)!.push({
      suite_key: s.suite_key,
      display_name: s.display_name,
      category: s.category,
      enabled_state: s.enabled_state,
      installed_version: s.installed_version,
      nexus_mod_id: s.nexus_mod_id,
      pairing_count: s.translation_pairings.length,
      pairing_names: s.translation_pairings.map((p) => p.translation_name ?? p.source_id),
      missing_zh_keys: s.missing_zh_keys,
      has_i18n_default: i18n,
      note_zh: note,
    });
  }
  const groups: LocalizationOverviewGroup[] = GROUPS.map((g, i) => {
    const items = buckets.get(g.kind)!.sort((a, b) => b.missing_zh_keys - a.missing_zh_keys || a.display_name.localeCompare(b.display_name));
    return { ...g, order: i + 1, count: items.length, items };
  });
  return {
    total_suites: counted.length,
    excluded_builtin_count: builtinExcluded + (suites.length - counted.length),
    total_pairings: pairingsCount,
    hint_zh: "只有第 3、4 类外部覆盖安装的汉化需要登记来源，这样模组更新后管家才能提醒你重装汉化。",
    groups,
  };
}
