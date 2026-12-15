// 浏览器预览 Mock 后端 · 极端数据 fixture（只在开发模式的 mock 里使用，生产构建不会引用）
// 用于窄窗口 / 高缩放下的布局回归：超长英文名（[CP] 前缀、无空格长串）、超长中文名、长作者 / 路径 / URL / 文件名、
// 大数字徽标、很长的汉化名。默认关闭，不影响常规 e2e 的数据；以下任一方式开启：
//   · 地址栏加 ?stress            （例如 http://127.0.0.1:1420/?stress）
//   · localStorage["sdv.mock.stress"] = "1"   （tests/e2e/layout.mjs 用这个）
import type { NexusCatalogSeed, SuiteSeed } from "./mock-seed";

export function stressEnabled(): boolean {
  try {
    if (typeof location !== "undefined" && new URLSearchParams(location.search).has("stress")) return true;
    return typeof localStorage !== "undefined" && localStorage.getItem("sdv.mock.stress") === "1";
  } catch {
    return false;
  }
}

const CP = "Pathoschild.ContentPatcher";
const WF = "Wildflour and HxW mods - Chinese Translation Team";

/** 一串不含空格的超长标识（文件夹名 / UniqueID / 作者），专门用来撑破 `min-width:auto` 的弹性项 */
export const NO_SPACE = "SuperLongModNameWithoutAnySpacesThatMustStillTruncateCorrectlyEverywhere_v2026";
export const LONG_ZH = "超长中文名称的模组用来测试界面截断是否正常以及在窄窗口高缩放下会不会挤压重叠的情况";
export const LONG_AUTHOR = "TheVeryLongAuthorNameWithoutAnySpaces_and_Collaborators_2026";
export const LONG_CATEGORY = "[3]超长分类名称用来测试分类列表和下拉框的截断效果";

export const STRESS_SUITES: SuiteSeed[] = [
  {
    name: "[CP] HXW Farmers Market Fisher Butcher Set", cat: "[2]家具装饰", author: WF, ver: "1.0.3", latest: "1.0.4", tier: "cosmetic",
    loc: "overlay_translation", nexus: "29001", fileId: 990001, tags: ["Wildflour", "家具"],
    comps: [{ id: "HxW.FarmersMarketFisherButcherSet.CP", folder: "[CP] HXW Farmers Market Fisher Butcher Set", kb: 8400, cp: CP, i18n: 30, zh: "partial" }],
  },
  {
    name: "[CP] H&W Farmers Market Bakery Set", cat: "[2]家具装饰", author: WF, ver: "1.0.3", tier: "cosmetic",
    loc: "overlay_translation", nexus: "29002", tags: ["Wildflour"],
    comps: [{ id: "HxW.FarmersMarketBakerySet.CP", folder: "[CP] H&W Farmers Market Bakery Set", kb: 6400, cp: CP }],
  },
  {
    name: "[CP] H&W Bakery Cafe Furniture", cat: "[2]家具装饰", author: WF, ver: "1.0.3", tier: "cosmetic",
    loc: "overlay_translation", nexus: "29003", tags: ["Wildflour"],
    comps: [{ id: "HxW.BakeryCafeFurniture.CP", folder: "[CP] H&W Bakery Cafe Furniture", kb: 5200, cp: CP }],
  },
  {
    name: "[CP] H&W Fairy Garden Indoor Furniture", cat: "[2]家具装饰", author: WF, ver: "1.0.3", tier: "cosmetic",
    loc: "overlay_translation", nexus: "29004", tags: ["Wildflour"],
    comps: [{ id: "HxW.FairyGardenIndoorFurniture.CP", folder: "[CP] H&W Fairy Garden Indoor Furniture", kb: 7300, cp: CP }],
  },
  {
    name: "[CP] H&W Boutique Bakery Furniture", cat: "[2]家具装饰", author: WF, ver: "1.0.3", tier: "cosmetic",
    loc: "overlay_translation", nexus: "29005", tags: ["Wildflour"],
    comps: [{ id: "HxW.BoutiqueBakeryFurniture.CP", folder: "[CP] H&W Boutique Bakery Furniture", kb: 4900, cp: CP }],
  },
  {
    name: `[CP]${NO_SPACE}`, cat: LONG_CATEGORY, author: LONG_AUTHOR, ver: "1.15.12-beta.20261215+build.987654", latest: "1.15.13-beta.20261231+build.999999", tier: "normal",
    loc: "untranslated", github: `${LONG_AUTHOR}/${NO_SPACE}-ExtremelyLongRepositoryName`, tags: ["超长标签名用来测试标签截断效果", NO_SPACE],
    comps: [
      { id: `${LONG_AUTHOR}.${NO_SPACE}`, folder: `[CP] ${NO_SPACE}/assets/${NO_SPACE}`, kb: 98_765_432, cp: CP, deps: [{ id: `${LONG_AUTHOR}.MissingFrameworkWithAnExtremelyLongUniqueIdentifier`, min: "10.20.30" }] },
      { id: `${LONG_AUTHOR}.${NO_SPACE}.Optional`, name: `${NO_SPACE} (Optional Add-on Pack)`, folder: `[CP] ${NO_SPACE} Optional`, kb: 320, cp: CP, sub: true },
    ],
  },
  {
    name: LONG_ZH, cat: LONG_CATEGORY, author: "超长中文作者名用来测试作者一栏的截断效果工作室", ver: "3.2.1", latest: "3.3.0", tier: "expansion",
    loc: "native_cn", nexus: "29007", tags: ["中文原生"],
    comps: [{ id: "ZhStudio.UltraLongChineseNamedExpansion", folder: `[CP] ${LONG_ZH}`, kb: 52_000, cp: CP, cjk: true, deps: ["ZhStudio.MissingChineseFramework"] }],
  },
];

/** 每条 = [模组名, 汉化名, 汉化 URL, 最新文件名] */
export const STRESS_PAIRINGS: [string, string, string, string | null][] = [
  ["[CP] HXW Farmers Market Fisher Butcher Set", "Wildflour and HxW mods - Chinese Translation Collection 野花与 HxW 系列家具模组简体中文汉化合集（含渔夫与屠夫摊位）", "https://www.nexusmods.com/stardewvalley/mods/29101?tab=files&file_id=990101&nmm=1&utm_source=very-long-query-string", "Wildflour and HxW mods - Chinese Translation Collection-29101-2-0-6-1734100000.zip"],
  ["[CP] H&W Farmers Market Bakery Set", "Wildflour and HxW mods - Chinese Translation Collection", "https://www.nexusmods.com/stardewvalley/mods/29101", null],
  ["[CP] H&W Bakery Cafe Furniture", "Wildflour and HxW mods - Chinese Translation Collection", "https://www.nexusmods.com/stardewvalley/mods/29101", null],
  ["[CP] H&W Fairy Garden Indoor Furniture", "Wildflour and HxW mods - Chinese Translation Collection", "https://www.nexusmods.com/stardewvalley/mods/29101", null],
  [`[CP]${NO_SPACE}`, `${NO_SPACE}_ChineseTranslation_zh-CN_Unofficial`, `https://github.com/${LONG_AUTHOR}/${NO_SPACE}-ChineseTranslation/releases/download/v1.15.12/${NO_SPACE}-zh.zip`, `${NO_SPACE}-ChineseTranslation-1.15.12-beta.zip`],
];

export const STRESS_PROFILE_NAME = "超长方案名称用来测试顶栏方案选择按钮在一千像素宽度下的截断效果 · 主存档";
export const STRESS_FARM_NAME = "超长农场名称用来测试存档卡片截断效果的向日葵农场";
export const STRESS_SAVE_FOLDER = `${NO_SPACE}_352718935`;
export const STRESS_DIR = `D:\\SteamLibrary\\steamapps\\common\\Stardew Valley\\${NO_SPACE}\\非常长的中文路径用来测试路径显示\\Mods`;
export const STRESS_ARCHIVE = `[CP] HXW Farmers Market Fisher Butcher Set - Wildflour and HxW mods-29001-1-0-4-1734100000000.zip`;
export const STRESS_JOB = `事务安装 12 项：[CP] HXW Farmers Market Fisher Butcher Set + ${NO_SPACE} + ${LONG_ZH}`;
/** 侧栏 / 页签 / 顶栏徽标统一抬到这个数，看四位数会不会把行撑开 */
export const STRESS_BADGE = 9999;

export const STRESS_CATALOG: NexusCatalogSeed[] = [
  {
    id: "29001", name: "[CP] HXW Farmers Market Fisher Butcher Set", author: WF, ver: "1.0.4", zh: "家具 农贸市场 渔夫 屠夫 Wildflour",
    summary: "A set of farmers market stalls for fishers and butchers. Requires Content Patcher. Compatible with Wildflour's Atelier Goods and all HxW furniture catalogues.",
    endorse: 9_999_999, downloads: 99_999_999, days: 1, mainFileId: 990001, mainKb: 8_400,
    trans: [
      { id: "29101", name: "Wildflour and HxW mods - Chinese Translation Collection 野花与 HxW 系列家具模组简体中文汉化合集", author: WF, ver: "2.0.6", kind: "nexus_overlay", summary: "Wildflour 与 HxW 全系列家具模组的简体中文汉化合集，包含农贸市场、面包房、仙女花园等所有子模组", endorse: 999_999, conf: 0.91, reason: "nexus_search_cn", fileId: 990101, fileName: STRESS_ARCHIVE, days: 2 },
    ],
  },
  {
    id: "29006", name: `[CP]${NO_SPACE}`, author: LONG_AUTHOR, ver: "1.15.13-beta.20261231+build.999999", zh: `超长 ${LONG_ZH}`,
    summary: `${NO_SPACE} ${NO_SPACE}`,
    endorse: 12, downloads: 34, days: 400, mainFileId: 990006, mainKb: 98_765_432,
  },
];
