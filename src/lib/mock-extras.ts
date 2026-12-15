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


/**
 * 模拟 Nexus 缩略图：生成「游戏截图」风格的像素场景（农田 / 室内 / 小镇水边），
 * 16:9、硬边像素、低饱和真实配色——比扁平插画更接近玩家实际看到的模组截图。仅开发环境 mock 使用。
 */
export function sceneSvg(seed: string, label?: string): string {
  const cacheKey = `${seed}|${label ?? ""}`;
  const hit = sceneCache.get(cacheKey);
  if (hit) return hit;
  const h = hash(seed);
  let r = h || 1;
  const rnd = () => {
    r ^= r << 13;
    r ^= r >>> 17;
    r ^= r << 5;
    return ((r >>> 0) % 1000) / 1000;
  };
  const W = 32;
  const H = 18;
  const T = 6;
  const kind = h % 3;
  const grass = ["#5f8a3c", "#6a9442", "#56803a", "#729b48"];
  const soil = ["#7a5634", "#6e4c2e", "#83603b"];
  const wood = ["#9c6b3f", "#a5744a", "#8f6238", "#b07d50"];
  const water = ["#3d7fa6", "#4789b0", "#3a7499"];
  const path = ["#b9a27a", "#c2ab83", "#ae976f"];
  const wall = ["#d9c7a3", "#cfbd98"];
  const cells: string[][] = [];
  for (let y = 0; y < H; y++) {
    const row: string[] = [];
    for (let x = 0; x < W; x++) {
      const p = <T,>(a: T[]) => a[Math.floor(rnd() * a.length)];
      let c: string;
      if (kind === 0) {
        // 农田：草地 + 一块耕地 + 小路
        const inField = x > 4 && x < 20 && y > 5 && y < 15;
        c = inField ? (y % 2 ? p(soil) : rnd() < 0.55 ? "#4e7d2f" : p(soil)) : x === 22 || x === 23 ? p(path) : p(grass);
      } else if (kind === 1) {
        // 室内：墙 + 木地板 + 地毯
        const rug = x > 10 && x < 22 && y > 9 && y < 15;
        c = y < 5 ? p(wall) : rug ? (x + y) % 4 === 0 ? "#8f3f3a" : "#a2504a" : p(wood);
      } else {
        // 小镇水边：草地 + 河 + 石板路
        const river = y > 10 + Math.round(Math.sin(x / 4) * 1.5) && y < 15 + Math.round(Math.sin(x / 4) * 1.5);
        c = river ? p(water) : y === 6 || y === 7 ? p(path) : p(grass);
      }
      row.push(c);
    }
    cells.push(row);
  }
  // 横向合并同色像素，记录成矩形（之后一次性画进 canvas，产出 PNG——和真实 N 网缩略图一样是位图，解码一次后浏览器会缓存）
  const ops: [number, number, number, number, string][] = [];
  for (let y = 0; y < H; y++) {
    let x0 = 0;
    for (let x = 1; x <= W; x++) {
      if (x === W || cells[y][x] !== cells[y][x0]) {
        ops.push([x0 * T, y * T, (x - x0) * T, T, cells[y][x0]]);
        x0 = x;
      }
    }
  }
  // 点缀物件：树 / 家具 / 房子
  const n = 4 + (h % 5);
  for (let i = 0; i < n; i++) {
    const x = Math.floor(rnd() * (W - 3)) * T;
    const y = Math.floor(rnd() * (H - 4)) * T;
    if (kind === 1) ops.push([x, Math.max(30, y), T * 3, T * 2, "#6d4a2c"], [x, Math.max(30, y), T * 3, 3, "#8a6440"]);
    else ops.push([x + T, y + T * 2, T, T * 2, "#5a3d24"], [x, y, T * 3, T * 2, "#2f5b2a"], [x + 3, y + 3, T, 3, "#41733a"]);
  }
  if (kind !== 1) ops.push([120 + (h % 40), 12, 36, 18, "#8c4a3a"], [120 + (h % 40), 30, 36, 18, "#d8c29c"], [132 + (h % 40), 36, 10, 12, "#6b4630"]);
  const png = rasterize(ops, label);
  if (png) {
    sceneCache.set(cacheKey, png);
    return png;
  }
  const rects = ops.map(([x, y, w, hh, f]) => `<rect x="${x}" y="${y}" width="${w}" height="${hh}" fill="${f}"/>`).join("");
  const text = label
    ? `<rect x="0" y="86" width="192" height="22" fill="#000" opacity="0.35"/><text x="96" y="101" text-anchor="middle" font-family="sans-serif" font-size="11" font-weight="600" fill="#fff">${label.replace(/[<&>"]/g, "")}</text>`
    : "";
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 192 108" shape-rendering="crispEdges">${rects}<rect width="192" height="108" fill="url(#v)"/>${text}<defs><radialGradient id="v" cx="50%" cy="45%" r="75%"><stop offset="60%" stop-color="#000" stop-opacity="0"/><stop offset="100%" stop-color="#000" stop-opacity="0.28"/></radialGradient></defs></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

const sceneCache = new Map<string, string>();
function rasterize(ops: [number, number, number, number, string][], label?: string): string | null {
  if (typeof document === "undefined") return null;
  const c = document.createElement("canvas");
  c.width = 192;
  c.height = 108;
  const g = c.getContext("2d");
  if (!g) return null;
  for (const [x, y, w, h, f] of ops) {
    g.fillStyle = f;
    g.fillRect(x, y, w, h);
  }
  const v = g.createRadialGradient(96, 49, 0, 96, 49, 110);
  v.addColorStop(0.6, "rgba(0,0,0,0)");
  v.addColorStop(1, "rgba(0,0,0,0.28)");
  g.fillStyle = v;
  g.fillRect(0, 0, 192, 108);
  if (label) {
    g.fillStyle = "rgba(0,0,0,0.35)";
    g.fillRect(0, 86, 192, 22);
    g.fillStyle = "#fff";
    g.font = "600 11px sans-serif";
    g.textAlign = "center";
    g.fillText(label, 96, 101);
  }
  // 转成 blob: 短链接（和真实后端返回图片地址一样是短字符串），避免几百 KB 的 data URL 在 mock 的深拷贝里拖慢列表
  const b64 = c.toDataURL("image/png").split(",")[1];
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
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
  // ── V1.1 快捷键雷达演示：F1 / P / B 三组故意冲突 ──
  "Pathoschild.LookupAnything": {
    data: { ToggleLookup: "F1", ToggleSearch: "LeftShift + F1", HideOnKeyUp: false, ShowDataMiningFields: false, ProgressionMode: false },
    labels: {
      ToggleLookup: ["查看信息", "指向物品 / NPC 后按下显示详情"],
      ToggleSearch: ["全局搜索", "打开物品搜索面板"],
      HideOnKeyUp: ["松开按键即关闭", null],
      ShowDataMiningFields: ["显示数据挖掘字段", "高级：显示内部 ID 等原始数据"],
      ProgressionMode: ["渐进模式", "隐藏尚未解锁的剧透信息"],
    },
  },
  "tstaples.GiftTasteHelper": {
    data: { ToggleKey: "F1", ShowOnlyKnownGifts: false, HideTasteWhenGiven: true, MaxGiftsToDisplay: 0 },
    labels: {
      ToggleKey: ["开关礼物喜好提示", null],
      ShowOnlyKnownGifts: ["只显示已知礼物", "仅显示送过一次的礼物喜好"],
      HideTasteWhenGiven: ["本周已送则隐藏", null],
      MaxGiftsToDisplay: ["最多显示数量", "0 = 不限制"],
    },
  },
  "Platonymous.Portraiture": {
    data: { MenuKey: "P", ShowPortraitsAboveBox: false, Active: "HD Portraits" },
    labels: {
      MenuKey: ["立绘切换菜单", "游戏内打开立绘包选择菜单"],
      ShowPortraitsAboveBox: ["立绘显示在对话框上方", null],
      Active: ["当前立绘包", null],
    },
  },
  "PeacefulEnd.FashionSense": {
    data: { QuickMenuKey: "P", HideHatWhenSwimming: true, DisableAppearanceAnimations: false },
    labels: {
      QuickMenuKey: ["快捷换装菜单", "无需手镜直接打开换装菜单"],
      HideHatWhenSwimming: ["游泳时隐藏帽子", null],
      DisableAppearanceAnimations: ["禁用外观动画", "低配电脑可开启以提升帧率"],
    },
  },
  "Pathoschild.ChestsAnywhere": {
    data: { Toggle: "B", ShowHoverTooltips: true, EnableShippingBin: true, Range: "Unlimited" },
    labels: {
      Toggle: ["打开箱子菜单", null],
      ShowHoverTooltips: ["悬停显示箱子名", null],
      EnableShippingBin: ["允许远程访问出货箱", null],
      Range: ["访问范围", "Unlimited / Location / Inaccessible"],
    },
  },
  "Annosz.UiInfoSuite2": {
    data: { OpenCalendarKeybind: "B", OpenQuestBoardKeybind: "H", ShowLuckIcon: true, ShowCropTooltips: true },
    labels: {
      OpenCalendarKeybind: ["打开日历", null],
      OpenQuestBoardKeybind: ["打开任务板", null],
      ShowLuckIcon: ["显示运气图标", null],
      ShowCropTooltips: ["显示作物成熟提示", null],
    },
  },
  "Bouhm.NPCMapLocations": {
    data: { MenuKey: "Tab", MinimapToggleKey: "OemPipe", ShowMinimap: true, NameTooltipMode: 1 },
    labels: {
      MenuKey: ["打开地图", null],
      MinimapToggleKey: ["开关小地图", null],
      ShowMinimap: ["显示小地图", null],
      NameTooltipMode: ["名字提示模式", "1 = 悬停显示，2 = 始终显示"],
    },
  },
  "Pathoschild.TractorMod": {
    data: { SummonTractor: "Backspace", DismissTractor: "Backspace", TractorSpeed: -2, HighlightRadius: false },
    labels: {
      SummonTractor: ["召唤拖拉机", null],
      DismissTractor: ["收回拖拉机", null],
      TractorSpeed: ["拖拉机速度", "-2 = 比步行稍快"],
      HighlightRadius: ["高亮作用范围", null],
    },
  },
  "CJBok.CheatsMenu": {
    data: { OpenMenuKey: "P", FreezeTimeKey: "T", GrowCropsKey: "NumPad1" },
    labels: { OpenMenuKey: ["打开作弊菜单", null], FreezeTimeKey: ["冻结时间", null], GrowCropsKey: ["一键催熟作物", null] },
  },
  "CJBok.ItemSpawner": {
    data: { ShowMenuKey: "I", ReclaimPriceInMenuTrashCan: true },
    labels: { ShowMenuKey: ["打开物品生成菜单", null], ReclaimPriceInMenuTrashCan: ["垃圾桶返还售价", null] },
  },
};

const GENERIC: [string, unknown, string, string | null][] = [
  ["Enabled", true, "启用 Mod", null],
  ["ShowHudIcon", true, "显示 HUD 图标", "在屏幕角落显示状态图标"],
  ["ShowNotifications", true, "显示通知", "在屏幕左下角显示 Mod 提示消息"],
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

// ─────────────────────────── V1.1 · 素材预览 SVG 生成器 ───────────────────────────
// 全部为内联 SVG data URL（确定性、零网络、零位图），用于模拟本地 PNG 素材。

const svgUrl = (svg: string) => `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;

/** 原版村民调色：发色 / 衣服色 */
export const NPC_LOOK: Record<string, { hair: string; shirt: string; skin?: string }> = {
  Abigail: { hair: "#7b4fa8", shirt: "#d4a55c" },
  Haley: { hair: "#f2d16b", shirt: "#8fc3e8" },
  Sebastian: { hair: "#2b2b3a", shirt: "#3f4152" },
  Leah: { hair: "#c4612f", shirt: "#6f8f4a" },
  Penny: { hair: "#d9774a", shirt: "#e6d9a2" },
  Emily: { hair: "#3a6fd1", shirt: "#d9567a" },
  Maru: { hair: "#5a3825", shirt: "#8a5bb0", skin: "#c58c64" },
  Alex: { hair: "#6b4428", shirt: "#3f7d4c" },
  Elliott: { hair: "#b5542a", shirt: "#6b3c2a" },
  Harvey: { hair: "#4e3a2a", shirt: "#6f8a5a" },
  Sam: { hair: "#f0d85a", shirt: "#3e6db0" },
  Shane: { hair: "#3e3b5a", shirt: "#5b6b8a" },
  Caroline: { hair: "#4c9a5a", shirt: "#e8c26a" },
  Robin: { hair: "#d0582c", shirt: "#4e7f9e" },
  Lewis: { hair: "#8a8a8a", shirt: "#5a7a4a" },
  Linus: { hair: "#d9d0b8", shirt: "#7a6a4a" },
};

interface PortraitStyle {
  bg: string;
  bg2: string;
  outline: string;
  skin: string;
  blush: boolean;
  bigEyes: boolean;
  sparkle: boolean;
  hairTone: number;
}

const PORTRAIT_STYLES: PortraitStyle[] = [
  { bg: "#f7e7c6", bg2: "#efd6a8", outline: "#3b2a20", skin: "#f3c9a0", blush: true, bigEyes: false, sparkle: false, hairTone: 0 },
  { bg: "#dcebf3", bg2: "#c3dbe8", outline: "#2a2f45", skin: "#f6d2b4", blush: true, bigEyes: true, sparkle: true, hairTone: 18 },
  { bg: "#e9e1f2", bg2: "#d7c9e6", outline: "#3a2540", skin: "#efc3a2", blush: false, bigEyes: true, sparkle: false, hairTone: -14 },
  { bg: "#e4efdd", bg2: "#cfe1c4", outline: "#24301f", skin: "#e8b991", blush: true, bigEyes: false, sparkle: true, hairTone: 8 },
];

function shade(hex: string, amt: number): string {
  const n = parseInt(hex.slice(1), 16);
  const c = (v: number) => Math.max(0, Math.min(255, v + amt));
  const r = c((n >> 16) & 255);
  const g = c((n >> 8) & 255);
  const b = c(n & 255);
  return `#${((r << 16) | (g << 8) | b).toString(16).padStart(6, "0")}`;
}

/**
 * 立绘表情图（星露谷格式：64×64 一格，2 列 × 3 行 = 6 个表情）。
 * styleSeed 决定画风（同一立绘包画风统一），subject 决定角色外观。
 */
export function portraitSheetSvg(styleSeed: string, subject: string, pixel = true): string {
  const st = PORTRAIT_STYLES[hash(styleSeed) % PORTRAIT_STYLES.length];
  const look = NPC_LOOK[subject] ?? { hair: `#${(hash(subject) & 0x7f7f7f).toString(16).padStart(6, "0")}`, shirt: "#7a8a6a" };
  const hair = shade(look.hair, st.hairTone);
  const hairDark = shade(hair, -38);
  const skin = look.skin ?? st.skin;
  const cells: string[] = [];
  for (let e = 0; e < 6; e++) {
    const ox = (e % 2) * 64;
    const oy = Math.floor(e / 2) * 64;
    const R = (x: number, y: number, w: number, h: number, fill: string, extra = "") =>
      `<rect x="${x * 4}" y="${y * 4}" width="${w * 4}" height="${h * 4}" fill="${fill}"${extra}/>`;
    const parts: string[] = [];
    parts.push(`<rect width="64" height="64" fill="${e % 2 ? st.bg2 : st.bg}"/>`);
    if (pixel) {
      parts.push(R(3, 2, 10, 11, hairDark), R(2, 13, 12, 3, look.shirt), R(6, 12, 4, 2, skin));
      parts.push(R(4, 4, 8, 8, skin), R(4, 3, 8, 2, hair), R(3, 3, 1, 8, hair), R(12, 3, 1, 8, hair), R(5, 2, 6, 1, hair));
      if (hash(subject) % 2) parts.push(R(4, 5, 3, 1, hair));
      else parts.push(R(9, 5, 3, 1, hair));
      const eyeH = st.bigEyes ? 2 : 1;
      const eyeY = 7;
      if (e === 4) {
        parts.push(R(5, eyeY, 2, 1, "#e05a7a"), R(9, eyeY, 2, 1, "#e05a7a"));
      } else if (e === 1) {
        parts.push(R(5, eyeY + 1, 2, 1, st.outline), R(9, eyeY + 1, 2, 1, st.outline));
      } else {
        parts.push(R(5, eyeY, 2, eyeH, st.outline), R(9, eyeY, 2, eyeH, st.outline));
        if (st.sparkle) parts.push(R(5, eyeY, 1, 1, "#ffffff"), R(9, eyeY, 1, 1, "#ffffff"));
      }
      if (e === 5) parts.push(R(5, 6, 2, 1, hairDark), R(9, 6, 2, 1, hairDark));
      if (e === 2) parts.push(R(4, 6, 2, 1, hairDark), R(10, 6, 2, 1, hairDark));
      if (st.blush || e === 4) parts.push(R(4, 9, 2, 1, "#e98a8a", ' opacity="0.7"'), R(10, 9, 2, 1, "#e98a8a", ' opacity="0.7"'));
      const mouth: Record<number, string> = {
        0: R(7, 10, 2, 1, st.outline),
        1: R(6, 10, 4, 1, st.outline) + R(7, 11, 2, 1, "#c4515a"),
        2: R(7, 11, 2, 1, st.outline) + R(6, 10, 1, 1, st.outline) + R(9, 10, 1, 1, st.outline),
        3: R(7, 10, 3, 1, st.outline),
        4: R(6, 10, 4, 1, "#c4515a"),
        5: R(6, 11, 4, 1, st.outline),
      };
      parts.push(mouth[e]);
    } else {
      const c = (x: number, y: number, r: number, fill: string, extra = "") => `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}"${extra}/>`;
      const el = (x: number, y: number, rx: number, ry: number, fill: string) => `<ellipse cx="${x}" cy="${y}" rx="${rx}" ry="${ry}" fill="${fill}"/>`;
      parts.push(el(32, 30, 22, 24, hairDark), el(32, 62, 26, 12, look.shirt), el(32, 32, 16, 18, skin), el(32, 18, 18, 9, hair));
      const ey = e === 1 ? 33 : 32;
      const eyeR = st.bigEyes ? 3.4 : 2.4;
      parts.push(e === 4 ? c(25, ey, 3, "#e05a7a") + c(39, ey, 3, "#e05a7a") : c(25, ey, eyeR, st.outline) + c(39, ey, eyeR, st.outline));
      if (st.sparkle) parts.push(c(26, ey - 1, 1, "#fff") + c(40, ey - 1, 1, "#fff"));
      if (st.blush || e === 4) parts.push(c(22, 39, 3, "#e98a8a", ' opacity="0.55"') + c(42, 39, 3, "#e98a8a", ' opacity="0.55"'));
      const mouthD = ["M28 42 H36", "M27 41 Q32 46 37 41", "M28 44 Q32 40 36 44", "M28 42 Q32 43 36 41", "M28 41 Q32 45 36 41", "M27 43 H37"][e];
      parts.push(`<path d="${mouthD}" stroke="${st.outline}" stroke-width="1.8" fill="none" stroke-linecap="round"/>`);
    }
    cells.push(`<g transform="translate(${ox} ${oy})">${parts.join("")}</g>`);
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="192" viewBox="0 0 128 192"${pixel ? ' shape-rendering="crispEdges"' : ""}>${cells.join("")}</svg>`;
  return svgUrl(svg);
}

/** AT / 建筑贴图：季节外观（像素风） */
export function buildingSvg(seed: string, variant: string): string {
  const h = hash(seed + variant);
  const season = ["Spring", "Summer", "Fall", "Winter"].findIndex((s) => variant.includes(s));
  const roofs = ["#b5523a", "#3f7d6a", "#a5632a", "#6a7d9a", "#7a4f8c", "#8a5a3a"];
  const walls = ["#e8d2a8", "#d9b98a", "#c9a27a", "#efe4cf", "#b88a64"];
  const roof = roofs[(h + Math.max(0, season)) % roofs.length];
  const wall = walls[(h >>> 3) % walls.length];
  const ground = ["#7fb069", "#5e9a4e", "#c99a4a", "#e8eef2"][season < 0 ? 0 : season];
  const snow = season === 3 ? `<rect x="12" y="34" width="88" height="6" fill="#ffffff"/>` : "";
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="112" height="128" viewBox="0 0 112 128" shape-rendering="crispEdges"><rect width="112" height="128" fill="none"/><rect x="0" y="108" width="112" height="20" fill="${ground}"/><rect x="16" y="56" width="80" height="56" fill="${wall}"/><rect x="16" y="56" width="80" height="4" fill="${shade(wall, -30)}"/><path d="M8 60 L56 20 L104 60 Z" fill="${roof}"/><rect x="8" y="56" width="96" height="6" fill="${shade(roof, -40)}"/>${snow}<rect x="48" y="80" width="16" height="32" fill="${shade(wall, -70)}"/><rect x="58" y="94" width="3" height="3" fill="#f2d16b"/><rect x="24" y="72" width="16" height="14" fill="#9cc6e0"/><rect x="72" y="72" width="16" height="14" fill="#9cc6e0"/><rect x="31" y="72" width="2" height="14" fill="${shade(wall, -50)}"/><rect x="79" y="72" width="2" height="14" fill="${shade(wall, -50)}"/><rect x="${20 + (h % 60)}" y="100" width="6" height="8" fill="#e07a9a"/></svg>`;
  return svgUrl(svg);
}

/** Fashion Sense 发型 / 衣服贴图：三视角（像素风） */
export function fashionSvg(seed: string, kind: string): string {
  const h = hash(seed + kind);
  const colors = ["#c4612f", "#f2d16b", "#7b4fa8", "#2b2b3a", "#e98aa8", "#4c9a5a", "#3a6fd1"];
  const col = colors[h % colors.length];
  const dark = shade(col, -40);
  const frames = [0, 1, 2]
    .map((f) => {
      const ox = f * 32;
      if (kind === "Shirts") return `<rect x="${ox + 8}" y="34" width="16" height="18" fill="${col}"/><rect x="${ox + 4}" y="36" width="4" height="10" fill="${dark}"/><rect x="${ox + 24}" y="36" width="4" height="10" fill="${dark}"/><rect x="${ox + 14}" y="34" width="4" height="4" fill="#f3c9a0"/>`;
      if (kind === "Accessories") return `<rect x="${ox + 10}" y="14" width="12" height="4" fill="${col}"/><rect x="${ox + 13}" y="10" width="6" height="4" fill="#f2d16b"/><rect x="${ox + 15}" y="8" width="2" height="2" fill="#ffffff"/>`;
      const side = f === 1 ? `<rect x="${ox + 22}" y="18" width="4" height="${12 + (h % 10)}" fill="${dark}"/>` : f === 2 ? `<rect x="${ox + 8}" y="16" width="16" height="${14 + (h % 12)}" fill="${col}"/>` : "";
      return `<rect x="${ox + 8}" y="14" width="16" height="18" fill="#f3c9a0"/><rect x="${ox + 6}" y="8" width="20" height="8" fill="${col}"/><rect x="${ox + 6}" y="14" width="3" height="${10 + (h % 14)}" fill="${col}"/><rect x="${ox + 23}" y="14" width="3" height="${10 + ((h >>> 4) % 14)}" fill="${col}"/>${side}<rect x="${ox + 8}" y="8" width="16" height="2" fill="${shade(col, 30)}"/>`;
    })
    .join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="64" viewBox="0 0 96 64" shape-rendering="crispEdges">${frames}</svg>`;
  return svgUrl(svg);
}

/** UI 主题贴图：菜单框 + 图标格（像素风） */
export function uiSpriteSvg(seed: string, label: string): string {
  const h = hash(seed);
  const frames = [
    ["#d9a066", "#8f5a2a", "#f7e1b5"],
    ["#a8c69f", "#4d6b4a", "#eef5e6"],
    ["#c9b6e0", "#6a4f8c", "#f4eefa"],
    ["#b8d4e6", "#3b6e8f", "#eef6fb"],
  ][h % 4];
  const [mid, dark, light] = frames;
  const icons = Array.from({ length: 6 }, (_, i) => {
    const c = ["#e05a5a", "#f2d16b", "#6fbf73", "#5a9ae0", "#c07ae0", "#e0a05a"][(h + i) % 6];
    return `<rect x="${20 + i * 36}" y="96" width="24" height="24" fill="${light}" stroke="${dark}" stroke-width="2"/><rect x="${26 + i * 36}" y="102" width="12" height="12" fill="${c}"/>`;
  }).join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="144" viewBox="0 0 256 144" shape-rendering="crispEdges"><rect x="4" y="4" width="248" height="80" fill="${dark}"/><rect x="8" y="8" width="240" height="72" fill="${mid}"/><rect x="14" y="14" width="228" height="60" fill="${light}"/><rect x="24" y="26" width="${80 + (h % 60)}" height="8" fill="${dark}" opacity="0.6"/><rect x="24" y="42" width="${120 + (h % 80)}" height="6" fill="${dark}" opacity="0.35"/><rect x="24" y="54" width="${90 + (h % 50)}" height="6" fill="${dark}" opacity="0.35"/><text x="236" y="70" text-anchor="end" font-family="monospace" font-size="9" fill="${dark}">${label.replace(/[<&>"]/g, "").slice(0, 20)}</text>${icons}</svg>`;
  return svgUrl(svg);
}

/** 农场地图俯视封面 */
export function farmMapSvg(seed: string, label?: string): string {
  const h = hash(seed);
  const grass = ["#7fb069", "#8cbf6a", "#6fa65a", "#9ac27a"][h % 4];
  const plots = Array.from({ length: 6 + (h % 6) }, (_, i) => {
    const x = 20 + ((h >>> i) % 150);
    const y = 60 + ((h >>> (i + 4)) % 70);
    return `<rect x="${x}" y="${y}" width="28" height="18" fill="#8a5a3a"/><rect x="${x + 2}" y="${y + 2}" width="24" height="14" fill="#a8743f"/>${[0, 1, 2].map((k) => `<rect x="${x + 4 + k * 8}" y="${y + 6}" width="4" height="4" fill="#4f9a3f"/>`).join("")}`;
  }).join("");
  const trees = Array.from({ length: 10 + (h % 8) }, (_, i) => {
    const x = (h >>> (i % 20)) % 240;
    const y = i % 2 ? 4 + ((h >>> i) % 24) : 150 + ((h >>> i) % 26);
    return `<circle cx="${x}" cy="${y}" r="${7 + (i % 4)}" fill="#3f7d4c"/>`;
  }).join("");
  const pond = `<ellipse cx="${170 + (h % 40)}" cy="${120 + (h % 20)}" rx="${18 + (h % 12)}" ry="12" fill="#6fb3d9"/>`;
  const text = label
    ? `<rect x="0" y="156" width="240" height="24" fill="#000" opacity="0.28"/><text x="120" y="173" text-anchor="middle" font-family="sans-serif" font-size="13" font-weight="700" fill="#fff">${label.replace(/[<&>"]/g, "").slice(0, 28)}</text>`
    : "";
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="240" height="180" viewBox="0 0 240 180"><rect width="240" height="180" fill="${grass}"/><path d="M0 ${44 + (h % 20)} H240" stroke="#d9c08a" stroke-width="8"/>${plots}${pond}<rect x="${30 + (h % 60)}" y="20" width="34" height="24" fill="#c9a27a"/><path d="M${26 + (h % 60)} 22 L${47 + (h % 60)} 8 L${68 + (h % 60)} 22 Z" fill="#b5523a"/>${trees}${text}</svg>`;
  return svgUrl(svg);
}

/** 通用小图标 */
export function iconSvg(seed: string): string {
  const h = hash(seed);
  const c = ["#2f6b4f", "#c98324", "#2e6699", "#7a4f8c", "#c94a38"][h % 5];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32" viewBox="0 0 32 32" shape-rendering="crispEdges"><rect x="4" y="4" width="24" height="24" fill="${shade(c, 60)}"/><rect x="8" y="8" width="16" height="16" fill="${c}"/><rect x="12" y="12" width="${4 + (h % 8)}" height="4" fill="#fff"/></svg>`;
  return svgUrl(svg);
}
