// Mock 后端 · M0.1 扩展数据：封面 SVG 生成、config.json 样例字段与 GMCM 中文标签
import type { ConfigFieldItem } from "./ipc-types";

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

const PALETTES: [string, string, string, string][] = [
  ["#f6d7a7", "#e9a86a", "#5f8f5a", "#2f6b4f"],
  ["#cfe3f0", "#9cc2dc", "#6f9e6a", "#3b6e4d"],
  ["#f8e3c4", "#f0b58a", "#c97b4a", "#7a4f3a"],
  ["#e6dcf0", "#b9a6d6", "#7a9b6e", "#4d6b4a"],
  ["#fbe9d0", "#f3c27a", "#9bb065", "#58733f"],
  ["#dcecf2", "#a9d0db", "#5b9a8b", "#2e6660"],
];

/** 生成温暖田园风格的 SVG 封面（data URL），模拟 Nexus 缩略图。 */
export function sceneSvg(seed: string, label?: string): string {
  const h = hash(seed);
  const [sky1, sky2, hill1, hill2] = PALETTES[h % PALETTES.length];
  const sunX = 40 + (h % 140);
  const sunY = 34 + ((h >>> 5) % 20);
  const hillA = 92 + ((h >>> 8) % 20);
  const hillB = 112 + ((h >>> 12) % 16);
  const trees = Array.from({ length: 4 + (h % 4) }, (_, i) => {
    const x = 12 + ((h >>> (i + 3)) % 216);
    const y = hillB - 6 + ((h >>> (i + 7)) % 18);
    const r = 7 + ((h >>> (i + 2)) % 6);
    return `<circle cx="${x}" cy="${y}" r="${r}" fill="${hill2}" opacity="0.9"/><rect x="${x - 1.5}" y="${y + r - 3}" width="3" height="7" fill="#6b4b2e"/>`;
  }).join("");
  const text = label
    ? `<text x="120" y="168" text-anchor="middle" font-family="sans-serif" font-size="15" font-weight="700" fill="#fff" opacity="0.92">${label.replace(/[<&>"]/g, "")}</text>`
    : "";
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 180"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${sky2}"/><stop offset="1" stop-color="${sky1}"/></linearGradient></defs><rect width="240" height="180" fill="url(#g)"/><circle cx="${sunX}" cy="${sunY}" r="16" fill="#fff6dc" opacity="0.9"/><path d="M0 ${hillA} Q 60 ${hillA - 26} 120 ${hillA} T 240 ${hillA - 6} V180 H0Z" fill="${hill1}"/><path d="M0 ${hillB} Q 80 ${hillB - 18} 150 ${hillB + 4} T 240 ${hillB} V180 H0Z" fill="${hill2}"/>${trees}<path d="M0 150 H240 V180 H0Z" fill="#000" opacity="0.18"/>${text}</svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

type Cfg = { data: Record<string, unknown>; labels: Record<string, [string, string | null]> };

const HANDWRITTEN: Record<string, Cfg> = {
  "Pathoschild.ContentPatcher": {
    data: {
      EnableDebugFeatures: false,
      GroupEditsByMod: true,
      Controls: { ToggleDebug: "F3", DebugPrevTexture: "LeftControl", DebugNextTexture: "RightControl" },
    },
    labels: {
      EnableDebugFeatures: ["启用调试功能", "开启 patch 调试命令与额外日志输出，会略微影响性能"],
      GroupEditsByMod: ["按 Mod 分组编辑", "在 patch summary 中按内容包分组显示编辑"],
      Controls: ["快捷键", "调试模式下的按键绑定（SButton 名称）"],
    },
  },
  "FlashShifter.StardewValleyExpandedCP": {
    data: {
      UseFrontierFarmMap: false,
      BiggerBackwoods: true,
      ShowLanceAsMarriageCandidate: true,
      ApplesCompatibilityMode: false,
      JojaMartRemodel: "Vanilla",
      MarnieSeasonalOutfits: true,
      ExpandedBoulderDifficulty: 2,
      DisabledFestivalEvents: [],
    },
    labels: {
      UseFrontierFarmMap: ["使用边境农场地图", "启用 SVE 附带的 Frontier Farm 农场布局（需新建存档）"],
      BiggerBackwoods: ["扩展后山区域", "开启扩大的 Backwoods 区域与新增采集点"],
      ShowLanceAsMarriageCandidate: ["兰斯可婚", "将 Lance 设为可结婚对象"],
      ApplesCompatibilityMode: ["Apples 兼容模式", "与 Apples NPC 同时安装时开启"],
      JojaMartRemodel: ["Joja 超市外观", "可选 Vanilla / Remodel"],
      MarnieSeasonalOutfits: ["玛妮季节服装", "启用 SVE 为玛妮提供的季节性服装"],
      ExpandedBoulderDifficulty: ["巨石难度", "1 = 简单，2 = 普通，3 = 困难"],
      DisabledFestivalEvents: ["禁用的节日事件", "填写要跳过的事件 ID 列表"],
    },
  },
  "LemurKat.EastScarpe.CP": {
    data: { EnableSeasonalOutfits: true, MarriageableSophia: true, LegacyPortraits: false, ESShopStock: "Expanded" },
    labels: {
      EnableSeasonalOutfits: ["季节服装", "东斯卡普 NPC 的季节性外观"],
      MarriageableSophia: ["Sophia 可婚", null],
      LegacyPortraits: ["使用旧版立绘", null],
      ESShopStock: ["商店货品", "Vanilla / Expanded"],
    },
  },
  "Pathoschild.Automate": {
    data: { Enabled: true, AutomationInterval: 60, Toggle: "None", PullGemstonesFromJunimoHuts: false, ConnectorNames: ["Workbench"], MachineOverrides: {} },
    labels: {
      Enabled: ["启用自动化", null],
      AutomationInterval: ["自动化间隔（tick）", "60 tick = 1 秒，数值越大越省性能"],
      Toggle: ["叠加层快捷键", null],
      PullGemstonesFromJunimoHuts: ["从祝尼魔小屋拉取宝石", null],
      ConnectorNames: ["连接器物品名", "这些物品会把相邻机器连接成一个组"],
      MachineOverrides: ["机器覆盖设置", "高级：按机器类型覆盖默认行为"],
    },
  },
};

const GENERIC: [string, unknown, string, string | null][] = [
  ["Enabled", true, "启用 Mod", null],
  ["ShowHudIcon", true, "显示 HUD 图标", "在屏幕角落显示状态图标"],
  ["ToggleKey", "F5", "开关快捷键", "使用 SMAPI SButton 名称，如 F5、LeftShift"],
  ["Volume", 0.8, "音量", "0 ~ 1"],
  ["MaxDistance", 12, "最大距离（格）", null],
  ["Blacklist", [], "黑名单", "不受此 Mod 影响的物品 ID"],
  ["UseSeasonalTextures", true, "使用季节贴图", null],
  ["Colors", { Primary: "#2f6b4f", Accent: "#c98324" }, "配色", null],
  ["LogLevel", "Info", "日志级别", "Trace / Debug / Info / Warn"],
  ["PriceMultiplier", 1.0, "价格倍率", null],
];

export function configFor(uniqueId: string): Cfg {
  if (HANDWRITTEN[uniqueId]) return JSON.parse(JSON.stringify(HANDWRITTEN[uniqueId])) as Cfg;
  const h = hash(uniqueId);
  const n = 3 + (h % 6);
  const data: Record<string, unknown> = {};
  const labels: Record<string, [string, string | null]> = {};
  for (let i = 0; i < n; i++) {
    const [k, v, l, d] = GENERIC[(h + i * 3) % GENERIC.length];
    if (k in data) continue;
    data[k] = JSON.parse(JSON.stringify(v));
    if ((h >>> i) % 3 !== 0) labels[k] = [l, d];
  }
  return { data, labels };
}

export function valueType(v: unknown): ConfigFieldItem["value_type"] {
  if (v === null) return "null";
  if (Array.isArray(v)) return "array";
  if (typeof v === "boolean") return "boolean";
  if (typeof v === "number") return "number";
  if (typeof v === "string") return "string";
  return "object";
}

export function toFields(data: Record<string, unknown>, labels: Record<string, [string, string | null]>): ConfigFieldItem[] {
  return Object.entries(data).map(([key, value]) => ({
    key,
    value,
    value_type: valueType(value),
    label_zh: labels[key]?.[0] ?? null,
    desc_zh: labels[key]?.[1] ?? null,
  }));
}
