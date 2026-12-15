// 角色图鉴的大白话：把后端的类别键、动作、条件、冲突翻成普通玩家看得懂的中文。
// 原则：界面上不出现英文枚举、内部键名和资源路径（这些只进「技术详情」折叠区）。
import type { NpcBackstageKind, NpcEditCounts, NpcEditKind, NpcModEditItem, NpcSummaryCard } from "./ipc-types";

export const NPC_KINDS = ["portrait", "appearance", "dialogue", "schedule", "character_data", "gift_tastes", "events"] as const;
export type NpcKind = (typeof NPC_KINDS)[number];

/** 类别：短名（卡片摘要用）、标题、说明、冲突时「都想整个替换这个角色的 ___」 */
export const NPC_KIND: Record<NpcKind, { short: string; title: string; hint: string; whole: string }> = {
  portrait: { short: "立绘", title: "立绘", hint: "对话框里那张大头像（各种表情）", whole: "立绘" },
  appearance: { short: "外观", title: "外观（行走图）", hint: "在地图上走来走去的小人", whole: "行走图" },
  dialogue: { short: "对话", title: "对话", hint: "日常聊天、婚后对话等台词", whole: "对话" },
  schedule: { short: "日程", title: "日程", hint: "每天几点去哪儿", whole: "日程" },
  character_data: { short: "资料", title: "角色资料", hint: "生日、住处、能不能结婚、显示名这些基础设定", whole: "基础资料" },
  gift_tastes: { short: "礼物", title: "礼物喜好", hint: "喜欢 / 讨厌收到什么礼物", whole: "礼物喜好" },
  events: { short: "事件", title: "剧情事件（粗略）", hint: "这个角色出场的过场剧情", whole: "剧情" },
};

export const kindOf = (k: NpcEditKind): NpcKind => ((NPC_KINDS as readonly string[]).includes(k) ? (k as NpcKind) : "events");

/** 卡片上一行改动摘要，例如「立绘 2 · 对话 18 · 事件 17」；没有改动时返回 null */
export function countsLine(c: NpcEditCounts, extra?: NpcEditCounts | null): string | null {
  const parts: string[] = [];
  for (const k of NPC_KINDS) {
    const n = c[k] + (extra ? extra[k] : 0);
    if (n > 0) parts.push(`${NPC_KIND[k].short} ${n}`);
  }
  return parts.length ? parts.join(" · ") : null;
}

/** 被美化过：原版角色有立绘 / 外观模组；模组新增角色要有「来源模组以外」的立绘 / 外观模组 */
export function isBeautified(c: NpcSummaryCard): boolean {
  const { portrait, appearance } = c.counts;
  if (c.source === "vanilla") return portrait + appearance > 0;
  if (c.avatar?.source === "mod" && c.avatar.suite_key && c.avatar.suite_key !== c.source_suite_key) return true;
  return portrait >= 2 || appearance >= 2;
}

/** 常见大型扩展的简称（玩家社区里都这么叫） */
const SOURCE_SHORT: [RegExp, string][] = [
  [/^stardew valley expanded$|^星露谷扩展/i, "SVE"],
  [/^ridgeside village$|^里村/i, "里村"],
  [/^east scarp$|^东斯卡普/i, "东斯卡普"],
  [/^sunberry village$|^阳莓村/i, "阳莓村"],
];

/** 来源模组名：去掉 [CP] 之类前缀；大型扩展用简称 */
export function shortSource(name: string | null | undefined): string {
  const clean = (name ?? "").replace(/^\s*(\[[^\]]*\]\s*)+/, "").trim();
  for (const [re, short] of SOURCE_SHORT) if (re.test(clean)) return short;
  return clean || "未知模组";
}

/** 角色主名 + 副名（中文名有就主显中文，英文名做副标题；相同就不重复） */
export function npcNames(c: Pick<NpcSummaryCard, "display_name" | "name_en" | "name_zh">): { main: string; sub: string | null } {
  const main = c.name_zh || c.display_name || c.name_en;
  const sub = c.name_en && c.name_en !== main ? c.name_en : null;
  return { main, sub };
}

const VANILLA_PLACES: Record<string, string> = {
  town: "镇上",
  seedshop: "皮埃尔的杂货店",
  saloon: "星之果实餐吧",
  farmhouse: "农舍",
  farm: "农场",
  beach: "海滩",
  mountain: "山上",
  forest: "煤矿森林",
  busstop: "巴士站",
  railroad: "铁路",
  hospital: "诊所",
  joja: "Joja 超市",
  jojamart: "Joja 超市",
  archaeologyhouse: "博物馆",
  manorhouse: "镇长家",
  haleyhouse: "两柳巷 2 号",
  samhouse: "柳巷 1 号",
  joshhouse: "河路 1 号",
  trailer: "拖车",
  trailer_big: "拖车",
  sciencehouse: "木匠铺",
  sebastianroom: "塞巴斯蒂安的房间",
  blacksmith: "铁匠铺",
  animalshop: "玛妮的牧场",
  leahhouse: "莉亚的小屋",
  elliotthouse: "艾利欧特的小屋",
  harveyroom: "哈维的房间",
  wizardhouse: "法师塔",
  woods: "秘密树林",
  desert: "沙漠",
  sandyhouse: "绿洲",
  mine: "矿井",
  tent: "莱纳斯的帐篷",
  communitycenter: "社区中心",
  islandsouth: "姜岛",
  beachnightmarket: "夜市",
};

/** 「事件脚本提及（粗略）：Town、SeedShop」→「出现在镇上、皮埃尔的杂货店的剧情里」 */
function eventSummary(item: NpcModEditItem): string {
  const places = item.targets
    .map((t) => t.split("/").pop() ?? "")
    .filter(Boolean)
    .map((p) => VANILLA_PLACES[p.toLowerCase()] ?? null);
  const known = [...new Set(places.filter((p): p is string => !!p))];
  const unknown = places.length - places.filter(Boolean).length;
  if (places.length === 0) return "在剧情里提到了这个角色";
  if (known.length === 0) return `在 ${places.length} 个地点的剧情里出现`;
  const head = known.slice(0, 3).join("、");
  const rest = known.length - 3 + unknown;
  return rest > 0 ? `在${head}等 ${places.length} 个地点的剧情里出现` : `在${head}的剧情里出现`;
}

/**
 * 每条改动「改了什么」：沿用后端的中文摘要，但去掉英文动作名、框架名和地名，
 * 例如「整图载入 (Load) 默认、海滩立绘」→「整张换掉默认、海滩立绘」。
 */
export function plainSummary(item: NpcModEditItem, kind: NpcKind): string {
  if (kind === "events") return eventSummary(item);
  const s = item.summary || "";
  if (/portraiture/i.test(s) || item.actions.some((a) => /portraiture/i.test(a))) {
    const n = Math.max(item.preview_assets.length, item.targets.length);
    return `高清立绘${n > 1 ? `（${n} 张）` : ""}`;
  }
  if (/hd\s*portraits/i.test(s) || item.actions.some((a) => /hdportraits/i.test(a))) return "高清立绘";
  const out = s
    .replace(/整图载入\s*\(Load\)\s*/gi, "整张换掉")
    .replace(/载入初始/g, "提供")
    .replace(/^替换/, "换了")
    .replace(/\s*\((?:Load|EditImage|EditData|Include)\)\s*/gi, "")
    .replace(/[A-Za-z][A-Za-z_]*\/[\w/{}.-]+/g, "")
    .trim();
  return out || `改了${NPC_KIND[kind].title}`;
}

/** 「按条件生效」的大白话解释；condition_note 来自后端，已经是中文标签（季节条件 · 配置项开关…） */
export function conditionText(item: NpcModEditItem): { short: string; long: string } | null {
  if (!item.is_conditional) return null;
  const note = (item.condition_note ?? "").replace(/立绘包[:：].*$/, "").trim();
  const bits = note
    .split(/\s*[·,，、]\s*/)
    .map((b) => b.trim())
    .filter(Boolean)
    .map((b) => CONDITION_WORD[b] ?? b.replace(/条件$/, ""));
  const what = bits.length ? [...new Set(bits)].join("、") : null;
  return {
    short: "看情况生效",
    long: what
      ? `只在满足条件时才生效（${what}）。其余时候游戏用别的模组或原版。`
      : "只在满足某些条件时才生效（比如季节、天气，或你在这个模组的设置里打开了某个开关）。其余时候游戏用别的模组或原版。",
  };
}

const CONDITION_WORD: Record<string, string> = {
  季节条件: "特定季节",
  天气条件: "特定天气",
  "好感/关系条件": "好感度或关系达到要求",
  "事件/节日条件": "看过某段剧情或在节日里",
  联动模组条件: "装了另一个相关模组",
  "地点/室内外条件": "在特定地点或室内外",
  配置项开关: "模组设置里的开关",
  动态条件: "游戏里的某些状态",
  按条件生效: "",
};

export const ROUGH_HINT = "事件是从剧情脚本里搜这个角色的名字找出来的，可能多算或漏算，仅供参考。";
export const WINNER_HINT = "几个模组都改了这里时，按加载顺序和优先级推测出来的最终效果；游戏里实际显示的可能因条件不同而变化。";

/** 冲突：同一类里互相顶掉的模组，按冲突资源分组成一句话 */
export interface ConflictLine {
  names: string[];
  items: NpcModEditItem[];
  text: string;
}

export function conflictLines(items: NpcModEditItem[], kind: NpcKind): ConflictLine[] {
  const byTarget = new Map<string, NpcModEditItem[]>();
  for (const it of items) {
    if (!it.enabled || !it.has_conflict) continue;
    const ts = it.conflict_targets.length ? it.conflict_targets : ["*"];
    for (const t of ts) {
      const k = t.toLowerCase();
      const arr = byTarget.get(k) ?? [];
      if (!arr.includes(it)) arr.push(it);
      byTarget.set(k, arr);
    }
  }
  const seen = new Set<string>();
  const out: ConflictLine[] = [];
  for (const group of byTarget.values()) {
    if (group.length < 2) continue;
    const sig = group.map((g) => g.suite_key).sort().join("|");
    if (seen.has(sig)) continue;
    seen.add(sig);
    const names = group.map((g) => g.display_name);
    const who = names.length === 2 ? `「${names[0]}」和「${names[1]}」` : `${names.slice(0, -1).map((n) => `「${n}」`).join("、")}和「${names.at(-1)}」`;
    out.push({
      names,
      items: group,
      text: `${who}都想整个替换这个角色的${NPC_KIND[kind].whole}，游戏只会用其中一个，另一个的改动会被顶掉。`,
    });
  }
  return out;
}

/** 技术详情里的动作名（保留英文原名，但附中文） */
export const ACTION_WORD: Record<string, string> = {
  Load: "整张载入",
  EditImage: "局部覆盖图片",
  EditData: "修改数据",
  Portraiture: "Portraiture 高清立绘",
  HDPortraits: "HD Portraits 高清立绘",
};

/** 剧情 / 幕后角色：短名（卡片、徽标）与说明 */
export const BACKSTAGE: Record<NpcBackstageKind, { label: string; hint: string }> = {
  story_actor: { label: "剧情角色", hint: "只在剧情或事件里出场：模组只给了立绘或行走图，没有日程、对话、礼物喜好这些日常设定" },
  hidden_npc: { label: "幕后角色", hint: "模组在幕后用的角色：不能交朋友或送礼，名字也只是占位（比如“???”）" },
};
