// 浏览器预览 Mock 后端 · 445 Mod 真实场景种子数据（确定性随机，脱敏）
import type { LocalizationMode, PriorityTier } from "./ipc-types";

export type DepSeed = string | { id: string; req?: boolean; min?: string };

export interface CompSeed {
  id: string;
  name?: string;
  folder: string;
  ver?: string;
  deps?: DepSeed[];
  cp?: string;
  kb?: number;
  config?: boolean;
  i18n?: number;
  zh?: "full" | "partial" | "none" | "newer";
  enabled?: boolean;
  minApi?: string;
  author?: string;
  rawKeys?: string[];
  sub?: boolean;
  cjk?: boolean;
}

export interface SuiteSeed {
  name: string;
  cat: string;
  author: string;
  ver: string;
  latest?: string;
  tier: PriorityTier;
  loc: LocalizationMode;
  nexus?: string;
  github?: string;
  fileId?: number;
  comps: CompSeed[];
  tags?: string[];
  load?: number;
  defer?: boolean;
  directCn?: boolean;
}

const CP = "Pathoschild.ContentPatcher";

export const CORE_SUITES: SuiteSeed[] = [
  // ── [1]前置 ──
  {
    name: "Content Patcher", cat: "[1]前置", author: "Pathoschild", ver: "2.8.0", latest: "2.8.1", tier: "framework",
    loc: "builtin_i18n", nexus: "1915", github: "Pathoschild/StardewMods", fileId: 131544, load: 1840, tags: ["必装"],
    comps: [{ id: CP, folder: "ContentPatcher", kb: 2860, config: true, i18n: 24, zh: "full", minApi: "4.0.0" }],
  },
  {
    name: "SpaceCore", cat: "[1]前置", author: "spacechase0", ver: "1.28.0", tier: "framework", loc: "builtin_i18n",
    nexus: "1348", github: "spacechase0/StardewValleyMods", load: 960, tags: ["必装"],
    comps: [{ id: "spacechase0.SpaceCore", folder: "SpaceCore", kb: 1420, config: true, i18n: 18, zh: "full" }],
  },
  {
    name: "Generic Mod Config Menu", cat: "[1]前置", author: "spacechase0", ver: "1.15.0", latest: "1.15.1", tier: "framework",
    loc: "builtin_i18n", nexus: "5098", github: "spacechase0/StardewValleyMods", fileId: 128870, load: 210, tags: ["必装"],
    comps: [{ id: "spacechase0.GenericModConfigMenu", folder: "GenericModConfigMenu", kb: 640, config: false, i18n: 31, zh: "partial" }],
  },
  {
    name: "Farm Type Manager (FTM)", cat: "[1]前置", author: "Esca", ver: "1.24.0", tier: "framework", loc: "untranslated",
    nexus: "3231", load: 520,
    comps: [{ id: "Esca.FarmTypeManager", folder: "FarmTypeManager", kb: 980, config: true }],
  },
  {
    name: "Json Assets", cat: "[1]前置", author: "spacechase0", ver: "1.11.10", tier: "framework", loc: "builtin_i18n",
    nexus: "1720", load: 640,
    comps: [{ id: "spacechase0.JsonAssets", folder: "JsonAssets", kb: 720, i18n: 6, zh: "full", deps: ["spacechase0.SpaceCore"] }],
  },
  {
    name: "Expanded Preconditions Utility", cat: "[1]前置", author: "Cherry", ver: "1.2.0", tier: "framework", loc: "untranslated",
    nexus: "6529", load: 80,
    comps: [{ id: "Cherry.ExpandedPreconditionsUtility", folder: "ExpandedPreconditionsUtility", kb: 96 }],
  },
  {
    name: "Mail Framework Mod", cat: "[1]前置", author: "Digus", ver: "1.18.0", tier: "framework", loc: "untranslated",
    nexus: "1536", load: 120,
    comps: [{ id: "DIGUS.MailFrameworkMod", folder: "MailFrameworkMod", kb: 180 }],
  },
  {
    name: "Alternative Textures", cat: "[1]前置", author: "PeacefulEnd", ver: "7.1.0", latest: "7.2.1", tier: "framework",
    loc: "builtin_i18n", nexus: "9246", github: "Floogen/AlternativeTextures", fileId: 129902, load: 690,
    comps: [{ id: "PeacefulEnd.AlternativeTextures", folder: "AlternativeTextures", kb: 1260, config: true, i18n: 40, zh: "partial" }],
  },
  {
    name: "Stardew UI", cat: "[1]前置", author: "focustense", ver: "0.6.1", tier: "framework", loc: "untranslated",
    github: "focustense/StardewUI", load: 260,
    comps: [{ id: "focustense.StardewUI", folder: "StardewUI", kb: 1680 }],
  },
  {
    name: "Calcifer", cat: "[1]前置", author: "Selph", ver: "1.3.0", tier: "framework", loc: "untranslated", nexus: "28012",
    load: 70, comps: [{ id: "Selph.Calcifer", folder: "Calcifer", kb: 142, minApi: "4.6.0" }],
  },
  {
    name: "Cross-Mod Compatibility Tokens", cat: "[1]前置", author: "Spiderbuttons", ver: "1.1.2", tier: "framework",
    loc: "untranslated", nexus: "21369", load: 40,
    comps: [{ id: "Spiderbuttons.CMCT", folder: "CMCT", kb: 88, deps: [CP] }],
  },
  {
    name: "Unlockable Bundles", cat: "[1]前置", author: "DeLiXx", ver: "2.4.4", tier: "framework", loc: "builtin_i18n",
    nexus: "17265", load: 310,
    comps: [{ id: "DLX.Bundles", folder: "UnlockableBundles", kb: 410, i18n: 12, zh: "full" }],
  },

  // ── [1]SVE ──
  {
    name: "Stardew Valley Expanded", cat: "[1]SVE", author: "FlashShifter", ver: "1.15.11", latest: "1.15.12", tier: "expansion",
    loc: "overlay_translation", nexus: "3753", fileId: 132010, load: 4280, tags: ["必装", "存档关键"],
    comps: [
      {
        id: "FlashShifter.SVECode", folder: "Stardew Valley Expanded/Stardew Valley Expanded Code", kb: 3120, i18n: 36, zh: "newer",
        rawKeys: ["Nexus:???"], deps: ["spacechase0.SpaceCore", "Esca.FarmTypeManager"],
      },
      {
        id: "FlashShifter.StardewValleyExpandedCP", folder: "Stardew Valley Expanded/[CP] Stardew Valley Expanded", kb: 412000,
        config: true, i18n: 920, zh: "partial", rawKeys: ["Nexus:???"], cp: CP,
        deps: ["FlashShifter.SVECode", "Cherry.ExpandedPreconditionsUtility", { id: CP, min: "2.8.0" }],
      },
      {
        id: "FlashShifter.SVE-FTM", name: "Stardew Valley Expanded - FTM", folder: "Stardew Valley Expanded/[FTM] Stardew Valley Expanded",
        kb: 640, rawKeys: ["Nexus:???"], cp: "Esca.FarmTypeManager", sub: true,
      },
    ],
  },
  {
    name: "Grandpa's Farm", cat: "[1]SVE", author: "FlashShifter", ver: "1.3.4", tier: "expansion", loc: "builtin_i18n",
    nexus: "5045", load: 180, tags: ["农场地图"],
    comps: [{ id: "FlashShifter.GrandpasFarm", folder: "Grandpa's Farm/[CP] Grandpa's Farm", kb: 18400, i18n: 22, zh: "full", cp: CP, deps: ["FlashShifter.StardewValleyExpandedCP"] }],
  },
  {
    name: "Frontier Farm", cat: "[1]SVE", author: "FlashShifter", ver: "1.13.6", tier: "expansion", loc: "builtin_i18n",
    nexus: "3753", load: 120, tags: ["农场地图"],
    comps: [{ id: "FlashShifter.FrontierFarm", folder: "Frontier Farm", kb: 9600, i18n: 10, zh: "full", cp: CP, rawKeys: ["Nexus:-1"], sub: true }],
  },
  {
    name: "SVE 立绘重绘 · Seasonal Portraits", cat: "[1]SVE", author: "Poltergeister", ver: "2.1.0", tier: "cosmetic",
    loc: "untranslated", nexus: "10612", load: 260, tags: ["人物立绘"],
    comps: [{ id: "Poltergeister.SVESeasonalPortraits", folder: "SVE Seasonal Portraits", kb: 58200, cp: CP, deps: ["FlashShifter.StardewValleyExpandedCP"] }],
  },

  // ── [1]东斯卡普 ──
  {
    name: "East Scarp", cat: "[1]东斯卡普", author: "LemurKat", ver: "2.4.22", latest: "2.4.23", tier: "expansion",
    loc: "overlay_translation", nexus: "5787", fileId: 131288, load: 1580, tags: ["存档关键"],
    comps: [
      { id: "atravita.EastScarp", name: "East Scarp (SMAPI)", author: "atravita", folder: "East Scarp/EastScarp", kb: 820, rawKeys: ["-1"], sub: true },
      {
        id: "LemurKat.EastScarpe.CP", folder: "East Scarp/[CP] East Scarp", kb: 96000, config: true, i18n: 410, zh: "partial",
        rawKeys: ["Nexus:????"], cp: CP, deps: ["atravita.EastScarp", "Esca.FarmTypeManager"],
      },
    ],
  },
  {
    name: "Destroyable Bushes", cat: "[1]东斯卡普", author: "Esca", ver: "1.5.2", tier: "normal", loc: "untranslated",
    nexus: "6304", github: "Esca-MMC/DestroyableBushes", load: 60,
    comps: [{ id: "Esca.DestroyableBushes", folder: "DestroyableBushes", kb: 74, config: true, rawKeys: ["Nexus:6304", "GitHub:Esca-MMC/DestroyableBushes", "ModDrop:798245"] }],
  },
  {
    name: "Lurking in the Dark", cat: "[1]东斯卡普", author: "LemurKat", ver: "1.2.7", tier: "normal", loc: "overlay_translation",
    nexus: "13474", load: 220,
    comps: [{ id: "LemurKat.LurkingInTheDark", folder: "ES Lurking in the Dark", kb: 6400, i18n: 88, zh: "partial", cp: CP, deps: ["LemurKat.EastScarpe.CP"] }],
  },
  {
    name: "Sophia - East Scarp NPC", cat: "[1]东斯卡普", author: "LemurKat", ver: "1.4.0", tier: "normal", loc: "overlay_translation",
    nexus: "9312", load: 180,
    comps: [{ id: "LemurKat.Sophia", folder: "ES Sophia", kb: 7200, i18n: 140, zh: "full", cp: CP, deps: ["LemurKat.EastScarpe.CP"] }],
  },
  {
    name: "Juliet and Jessie the Joja Joke", cat: "[1]东斯卡普", author: "LemurKat", ver: "1.3.3", tier: "normal",
    loc: "overlay_translation", nexus: "10889", load: 190,
    comps: [{ id: "LemurKat.JulietJessie", folder: "ES Juliet and Jessie", kb: 8100, i18n: 160, zh: "partial", cp: CP, deps: ["LemurKat.EastScarpe.CP", "Spiderbuttons.CMCT"] }],
  },

  // ── [1]里村 ──
  {
    name: "Ridgeside Village", cat: "[1]里村", author: "Rafseazz", ver: "2.5.17", tier: "expansion", loc: "standalone_translation_mod",
    nexus: "7286", load: 3120, tags: ["必装", "存档关键"],
    comps: [
      {
        id: "Rafseazz.RSVCP", name: "Ridgeside Village (Content Patcher)", folder: "Ridgeside Village/[CP] Ridgeside Village", kb: 286000,
        config: true, i18n: 1240, zh: "newer", cp: CP, deps: ["Rafseazz.RidgesideVillage", "Esca.FarmTypeManager", "DIGUS.MailFrameworkMod"],
      },
      {
        id: "Rafseazz.RidgesideVillage", name: "Ridgeside Village (SMAPI)", folder: "Ridgeside Village/RidgesideVillage", kb: 1820,
        config: true, i18n: 64, zh: "newer", rawKeys: ["Nexus:-1"], sub: true, deps: ["spacechase0.SpaceCore"],
      },
      { id: "Rafseazz.RSVFTM", name: "Ridgeside Village (FTM)", folder: "Ridgeside Village/[FTM] Ridgeside Village", kb: 210, rawKeys: [""], sub: true, cp: "Esca.FarmTypeManager" },
    ],
  },
  {
    name: "里村 Ridgeside Village 简体中文汉化", cat: "[1]里村", author: "星露谷汉化组", ver: "2.5.16", tier: "expansion",
    loc: "standalone_translation_mod", load: 340,
    comps: [{ id: "Yuki.RSVChinese", folder: "[CP] RSV Chinese", kb: 9800, cp: CP, cjk: true, deps: ["Rafseazz.RSVCP"], rawKeys: ["Nexus:-1"] }],
  },
  {
    name: "RSV 绯红节庆扩展", cat: "[1]里村", author: "Rafseazz", ver: "1.0.4", tier: "normal", loc: "builtin_i18n", nexus: "19834",
    load: 110, comps: [{ id: "Rafseazz.RSVFestivals", folder: "RSV Festival Additions", kb: 3400, i18n: 46, zh: "full", cp: CP, deps: ["Rafseazz.RSVCP"] }],
  },

  // ── [1]阳莓村 ──
  {
    name: "Sunberry Village", cat: "[1]阳莓村", author: "skellady", ver: "1.0.6", latest: "1.0.7", tier: "expansion",
    loc: "overlay_translation", nexus: "11092", fileId: 130771, load: 2240, defer: true,
    comps: [
      { id: "skellady.SBVCP", folder: "Sunberry Village/[CP] Sunberry Village", kb: 174000, config: true, i18n: 860, zh: "partial", cp: CP, deps: ["skellady.SBVSMAPI", "DLX.Bundles"] },
      { id: "skellady.SBVSMAPI", name: "Sunberry Village (SMAPI)", folder: "Sunberry Village/SunberryVillage", kb: 940, rawKeys: ["Nexus:-1"], sub: true, deps: ["spacechase0.SpaceCore"] },
      { id: "skellady.SBVFTM", name: "Sunberry Village FTM", folder: "Sunberry Village/[FTM] Sunberry Village", kb: 120, rawKeys: ["Nexus:null"], sub: true, cp: "Esca.FarmTypeManager" },
    ],
  },
  {
    name: "Atelier Cauldron", cat: "[1]阳莓村", author: "Wildflour", ver: "2.2.1", tier: "normal", loc: "standalone_translation_mod",
    nexus: "22926", load: 160,
    comps: [{ id: "Atelier.Cauldron", folder: "[1]NPC/野面粉/CAULDRON/Cauldron", kb: 5200, config: true, cp: CP }],
  },
  {
    name: "[CP] Atelier Cauldron Chinese Translation Pack", cat: "[1]阳莓村", author: "Translator", ver: "2.0", tier: "normal",
    loc: "standalone_translation_mod", load: 40,
    comps: [{ id: "wildflour.AtelierChinese.CP", folder: "[1]NPC/野面粉/CAULDRON/Chinese translation-Cauldron", kb: 380, cjk: true, cp: CP, rawKeys: ["Nexus:???"], deps: [{ id: "Atelier.Cauldron", req: true }] }],
  },
  {
    name: "Wildflour's Atelier Goods", cat: "[1]阳莓村", author: "Wildflour", ver: "1.6.2", tier: "cosmetic", loc: "overlay_translation",
    nexus: "19032", load: 210,
    comps: [{ id: "Wildflour.AtelierGoods", folder: "[1]NPC/野面粉/Atelier Goods", kb: 14800, i18n: 120, zh: "none", cp: CP, deps: ["spacechase0.JsonAssets"] }],
  },

  // ── [2]农场地图 ──
  {
    name: "Immersive Farm 2 Remastered", cat: "[2]农场地图", author: "Zhuria", ver: "3.2.0", tier: "expansion", loc: "builtin_i18n",
    nexus: "1531", load: 260, tags: ["农场地图"],
    comps: [{ id: "Zhuria.ImmersiveFarm2Remastered", folder: "[CP] Immersive Farm 2 Remastered", kb: 22400, config: true, i18n: 14, zh: "full", cp: CP, enabled: false }],
  },
  {
    name: "Lumisteria Mountain Farm", cat: "[2]农场地图", author: "Lumisteria", ver: "1.1.6", tier: "expansion", loc: "builtin_i18n",
    nexus: "8433", load: 140, tags: ["农场地图"],
    comps: [{ id: "Lumisteria.MountainFarm", folder: "[CP] Lumisteria Mountain Farm", kb: 12800, config: true, i18n: 9, zh: "partial", cp: CP, enabled: false }],
  },

  {
    name: "Crystal Greenhouse Remastered", cat: "[2]农场地图", author: "Aimon111", ver: "2.4.0", tier: "cosmetic", loc: "untranslated",
    nexus: "9811", load: 120, tags: ["温室地图"],
    comps: [{ id: "Aimon111.CrystalGreenhouse", folder: "[CP] Crystal Greenhouse Remastered", kb: 9600, config: true, cp: CP }],
  },
  {
    name: "Bigger Greenhouse Expansion", cat: "[2]农场地图", author: "Kisaa", ver: "1.3.1", tier: "cosmetic", loc: "builtin_i18n",
    nexus: "10236", load: 80, tags: ["温室地图"],
    comps: [{ id: "Kisaa.BiggerGreenhouse", folder: "[CP] Bigger Greenhouse Expansion", kb: 5400, i18n: 6, zh: "full", cp: CP, enabled: false }],
  },
  {
    name: "Cozy Farmhouse Interior Remodel", cat: "[2]农场地图", author: "Tofu", ver: "1.8.2", tier: "cosmetic", loc: "untranslated",
    nexus: "12044", load: 90, tags: ["农舍室内"],
    comps: [{ id: "Tofu.CozyFarmhouseInterior", folder: "[CP] Cozy Farmhouse Interior Remodel", kb: 7200, config: true, cp: CP }],
  },
  {
    name: "Deluxe Cellar & Farm Cave", cat: "[2]农场地图", author: "Ilyeana", ver: "1.2.0", tier: "cosmetic", loc: "builtin_i18n",
    nexus: "13377", load: 60, tags: ["农舍室内"],
    comps: [{ id: "Ilyeana.DeluxeCellarCave", folder: "[CP] Deluxe Cellar & Farm Cave", kb: 4100, i18n: 4, zh: "partial", cp: CP, enabled: false }],
  },

  // ── [1]功能性 ──
  {
    name: "Automate", cat: "[1]功能性", author: "Pathoschild", ver: "2.3.2", tier: "normal", loc: "builtin_i18n", nexus: "1063",
    github: "Pathoschild/StardewMods", load: 420, tags: ["必装"],
    comps: [{ id: "Pathoschild.Automate", folder: "Automate", kb: 690, config: true, i18n: 42, zh: "full" }],
  },
  {
    name: "Lookup Anything", cat: "[1]功能性", author: "Pathoschild", ver: "1.46.0", latest: "1.47.0", tier: "normal", loc: "builtin_i18n",
    nexus: "541", github: "Pathoschild/StardewMods", fileId: 131560, load: 380, tags: ["必装"],
    comps: [{ id: "Pathoschild.LookupAnything", folder: "LookupAnything", kb: 1780, config: true, i18n: 380, zh: "partial" }],
  },
  {
    name: "Chests Anywhere", cat: "[1]功能性", author: "Pathoschild", ver: "1.24.2", tier: "normal", loc: "builtin_i18n", nexus: "518",
    github: "Pathoschild/StardewMods", load: 150,
    comps: [{ id: "Pathoschild.ChestsAnywhere", folder: "ChestsAnywhere", kb: 520, config: true, i18n: 54, zh: "full" }],
  },
  {
    name: "UI Info Suite 2", cat: "[1]功能性", author: "Annosz", ver: "2.3.6", latest: "2.3.7", tier: "normal", loc: "overlay_translation",
    github: "Annosz/UIInfoSuite2", load: 290,
    comps: [{ id: "Annosz.UiInfoSuite2", folder: "UIInfoSuite2", kb: 610, config: true, i18n: 96, zh: "partial", rawKeys: ["GitHub:Annosz/UIInfoSuite2"] }],
  },
  {
    name: "CJB Cheats Menu", cat: "[1]功能性", author: "CJBok", ver: "1.38.0", tier: "normal", loc: "builtin_i18n", nexus: "4",
    load: 140, tags: ["测试中"], comps: [{ id: "CJBok.CheatsMenu", folder: "CJBCheatsMenu", kb: 460, config: true, i18n: 210, zh: "full", enabled: false }],
  },
  {
    name: "CJB Item Spawner", cat: "[1]功能性", author: "CJBok", ver: "2.6.0", tier: "normal", loc: "builtin_i18n", nexus: "93",
    load: 90, tags: ["测试中"], comps: [{ id: "CJBok.ItemSpawner", folder: "CJBItemSpawner", kb: 300, config: true, i18n: 40, zh: "full", enabled: false }],
  },
  {
    name: "NPC Map Locations", cat: "[1]功能性", author: "Bouhm", ver: "3.3.1", tier: "normal", loc: "builtin_i18n", nexus: "239",
    load: 240, comps: [{ id: "Bouhm.NPCMapLocations", folder: "NPCMapLocations", kb: 2100, config: true, i18n: 28, zh: "full" }],
  },
  {
    name: "Tractor Mod", cat: "[1]功能性", author: "Pathoschild", ver: "4.20.1", tier: "normal", loc: "builtin_i18n", nexus: "1401",
    github: "Pathoschild/StardewMods", load: 130,
    comps: [{ id: "Pathoschild.TractorMod", folder: "TractorMod", kb: 840, config: true, i18n: 12, zh: "full" }],
  },
  {
    name: "多角恋甜蜜 Polyamory Sweet", cat: "[1]功能性", author: "aedenthorn & 中文作者", ver: "1.4.3", tier: "normal",
    loc: "native_cn", nexus: "20750", load: 180,
    comps: [{ id: "ApryllForever.PolyamorySweetLove", name: "多角恋甜蜜", folder: "PolyamorySweet/[CP] Polyamory Sweet", kb: 2300, cjk: true, cp: CP }],
  },
  {
    name: "Better Junimos", cat: "[1]功能性", author: "hawkfalcon", ver: "2.1.4", tier: "normal", loc: "untranslated", nexus: "2221",
    load: 70, comps: [{ id: "hawkfalcon.BetterJunimos", folder: "Better Junimos", kb: 260, config: true }],
  },
  {
    name: "Mister Ginger (Cat NPC) 汉化", cat: "[1]功能性", author: "汉化志愿者", ver: "1.5.0", tier: "normal",
    loc: "standalone_translation_mod", load: 30,
    comps: [{ id: "zh.MisterGingerCN", folder: "Mister Ginger 汉化", kb: 140, cjk: true, cp: CP, deps: [{ id: "Hime.MisterGinger", req: true }] }],
  },
  {
    name: "Dynamic Game Assets 物品包", cat: "[1]功能性", author: "Legacy", ver: "1.0.2", tier: "normal", loc: "untranslated",
    nexus: "13201", load: 0,
    comps: [{ id: "legacy.DGAFruitPack", folder: "[DGA] Legacy Fruit Pack", kb: 2200, deps: [{ id: "spacechase0.DynamicGameAssets", req: true }] }],
  },
  {
    name: "Better Crafting", cat: "[1]功能性", author: "KhloeLeclair", ver: "2.15.0", tier: "normal", loc: "builtin_i18n", nexus: "11115",
    load: 330, comps: [{ id: "leclair.bettercrafting", folder: "BetterCrafting", kb: 1440, config: true, i18n: 160, zh: "full", deps: [{ id: "spacechase0.SpaceCore", min: "1.29.0" }] }],
  },
  {
    name: "Shop Tile Framework", cat: "[1]功能性", author: "Cherry", ver: "1.0.12", tier: "framework", loc: "untranslated",
    nexus: "5005", load: 60, comps: [{ id: "Cherry.ShopTileFramework", folder: "ShopTileFramework", kb: 210 }],
  },
  {
    name: "Shop Tile Framework（重复副本）", cat: "[1]功能性", author: "Cherry", ver: "1.0.11", tier: "framework", loc: "untranslated",
    nexus: "5005", load: 0, comps: [{ id: "Cherry.ShopTileFramework", folder: "ShopTileFramework - 副本", kb: 205 }],
  },

  // ── [1]美化 ──
  {
    name: "Elle's Seasonal Buildings", cat: "[1]美化", author: "Elle", ver: "1.3.2", tier: "cosmetic", loc: "untranslated",
    nexus: "1022", load: 380, comps: [{ id: "Elle.SeasonalBuildings", folder: "Elle's Seasonal Buildings", kb: 64200, config: true, cp: CP, deps: ["PeacefulEnd.AlternativeTextures"] }],
  },
  {
    name: "Seasonal Villager Outfits", cat: "[1]美化", author: "Poltergeister", ver: "5.2.3", latest: "5.3.0", tier: "cosmetic",
    loc: "direct_content_cn", nexus: "5450", fileId: 130112, load: 540, directCn: true,
    comps: [{ id: "Poltergeister.SeasonalVillagerOutfits", folder: "Seasonal Villager Outfits", kb: 128000, config: true, cp: CP, cjk: true }],
  },
  {
    name: "DaisyNiko's Earthy Recolor", cat: "[1]美化", author: "DaisyNiko", ver: "1.5.0", tier: "cosmetic", loc: "untranslated",
    nexus: "5255", load: 310, tags: ["重色调"], comps: [{ id: "DaisyNiko.EarthyRecolour", folder: "Earthy Recolor", kb: 42000, config: true, cp: CP }],
  },
  {
    name: "Wildflower Grass Field", cat: "[1]美化", author: "Brightdusk", ver: "1.4.1", tier: "cosmetic", loc: "untranslated",
    nexus: "1734", load: 95, comps: [{ id: "Brightdusk.WildflowerGrass", folder: "Wildflower Grass Field", kb: 8800, cp: CP }],
  },
  {
    name: "Gwen's Medieval Buildings", cat: "[1]美化", author: "Gwen", ver: "2.0.1", tier: "cosmetic", loc: "untranslated",
    nexus: "7843", load: 260, comps: [{ id: "Gwen.MedievalBuildings", folder: "Gwen's Medieval Buildings", kb: 37000, config: true, cp: CP, deps: [{ id: "PeacefulEnd.AlternativeTextures", min: "7.2.0" }] }],
  },
  {
    name: "Diverse Stardew Valley (DSV)", cat: "[1]美化", author: "Siviruu", ver: "3.1.4", tier: "cosmetic", loc: "builtin_i18n",
    nexus: "8762", load: 880, tags: ["人物立绘"], comps: [{ id: "Siviruu.DSV", folder: "Diverse Stardew Valley", kb: 156000, config: true, i18n: 30, zh: "full", cp: CP }],
  },
  {
    name: "Vibrant Pastoral Recolor", cat: "[1]美化", author: "Lita", ver: "1.6.4", tier: "cosmetic", loc: "untranslated",
    nexus: "6367", load: 220, tags: ["重色调"], comps: [{ id: "Lita.VibrantPastoral", folder: "Vibrant Pastoral", kb: 31000, config: true, cp: CP, enabled: false }],
  },
  {
    name: "Vintage Interface v2", cat: "[1]美化", author: "Lunastre", ver: "2.3.0", tier: "cosmetic", loc: "untranslated",
    nexus: "4697", load: 70, tags: ["UI 美化"],
    comps: [{ id: "Lunastre.VintageInterface2", folder: "[CP] Vintage Interface v2", kb: 6800, config: true, cp: CP }],
  },
  {
    name: "Overgrown Flowery Interface", cat: "[1]美化", author: "Mizu", ver: "1.6.1", tier: "cosmetic", loc: "untranslated",
    nexus: "2054", load: 55, tags: ["UI 美化"],
    comps: [{ id: "Mizu.OvergrownFloweryInterface", folder: "[CP] Overgrown Flowery Interface", kb: 3900, cp: CP, enabled: false }],
  },
  {
    name: "Earthy Interface", cat: "[1]美化", author: "DaisyNiko", ver: "1.1.4", tier: "cosmetic", loc: "untranslated",
    nexus: "5598", load: 40, tags: ["UI 美化"],
    comps: [{ id: "DaisyNiko.EarthyInterface", folder: "[CP] Earthy Interface", kb: 2700, cp: CP, enabled: false }],
  },
];

const FILLER_CATS: { cat: string; count: number; tier: PriorityTier }[] = [
  { cat: "[1]功能性", count: 92, tier: "normal" },
  { cat: "[1]美化", count: 80, tier: "cosmetic" },
  { cat: "[2]NPC扩充", count: 66, tier: "normal" },
  { cat: "[3]家具装饰", count: 52, tier: "cosmetic" },
  { cat: "[1]前置", count: 20, tier: "framework" },
];

const ADJ = ["Better", "Simple", "Lively", "Seasonal", "Tiny", "Cozy", "Extra", "Hidden", "Custom", "More", "Rustic", "Golden", "Gentle", "Quiet", "Smart", "Happy", "Magic", "Ancient", "Wild", "Starry"];
const NOUN: Record<string, string[]> = {
  "[1]功能性": ["Fishing", "Crafting", "Sprinklers", "Chests", "Quests", "Bundles", "Shops", "Machines", "Forage", "Recipes", "Mining", "Friendship", "Calendar", "Hotkeys", "Inventory", "Tools", "Weather", "Animals", "Mail", "Gifts"],
  "[1]美化": ["Portraits", "Trees", "Water", "Fences", "Paths", "Lanterns", "Crops", "Hair", "Clothes", "Seasons", "Grass", "Flowers", "Bridges", "Weddings", "UI", "Cursors", "Sky", "Interiors", "Roofs", "Fonts"],
  "[2]NPC扩充": ["Villagers", "Wanderer", "Merchant", "Witch", "Florist", "Baker", "Knight", "Scholar", "Fisher", "Painter", "Twins", "Bard", "Ranger", "Herbalist", "Alchemist", "Sailor", "Musician", "Cook", "Hermit", "Twins Redux"],
  "[3]家具装饰": ["Furniture", "Rugs", "Windows", "Wallpapers", "Beds", "Kitchen", "Lamps", "Shelves", "Plants", "Tables", "Sofas", "Paintings", "Curtains", "Clocks", "Cabinets", "Mirrors", "Desks", "Stoves", "Bathroom", "Garden Decor"],
  "[1]前置": ["Core", "Framework", "Utils", "API", "Tokens", "Toolkit", "Loader", "Bridge", "Patcher", "Hooks", "Lib", "Runtime", "Compat", "Schema", "Events"],
};
const AUTHORS = ["Airyn", "aedenthorn", "atravita", "Shockah", "Espy", "Kisaa", "Lumisteria", "Mizu", "Nom0ri", "Pet", "Sakura", "Tofu", "Ilyeana", "Hime", "Bog", "Jen", "Rokugin", "Ophelia", "Moonslime", "Yri"];

function mulberry32(seed: number) {
  let a = seed;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** 生成补足至 445 个 manifest 的常规 Mod。 */
export function buildFillerSuites(targetManifests: number, existing: number): SuiteSeed[] {
  const rnd = mulberry32(20261214);
  const pick = <T,>(xs: T[]) => xs[Math.floor(rnd() * xs.length)];
  const out: SuiteSeed[] = [];
  let manifests = existing;
  const used = new Set<string>();
  let nexusId = 24000;
  for (const { cat, count, tier } of FILLER_CATS) {
    const nouns = NOUN[cat];
    for (let i = 0; i < count && manifests < targetManifests; i++) {
      let name = "";
      for (let g = 0; g < 40; g++) {
        name = `${pick(ADJ)} ${pick(nouns)}`;
        if (!used.has(name)) break;
      }
      if (used.has(name)) name = `${name} ${i}`;
      used.add(name);
      const author = pick(AUTHORS);
      const idBase = `${author.replace(/[^A-Za-z0-9]/g, "")}.${name.replace(/[^A-Za-z0-9]/g, "")}`;
      const r = rnd();
      const loc: LocalizationMode =
        r < 0.36 ? "builtin_i18n" : r < 0.62 ? "untranslated" : r < 0.8 ? "overlay_translation" : r < 0.9 ? "native_cn" : r < 0.94 ? "direct_content_cn" : "builtin_i18n";
      const multi = rnd() < 0.18 ? 2 + Math.floor(rnd() * 2) : 1;
      const isCp = cat !== "[1]前置" && rnd() < 0.78;
      const hasI18n = loc === "builtin_i18n" || loc === "overlay_translation";
      const maj = 1 + Math.floor(rnd() * 3);
      const ver = `${maj}.${Math.floor(rnd() * 12)}.${Math.floor(rnd() * 9)}`;
      const hasUpdate = rnd() < 0.08;
      const latest = hasUpdate ? `${maj}.${Math.floor(rnd() * 12) + 12}.0` : undefined;
      const disabledSuite = rnd() < 0.11;
      const comps: CompSeed[] = [];
      for (let c = 0; c < multi && manifests < targetManifests; c++) {
        const sub = c > 0;
        const deps: DepSeed[] = [];
        if (cat === "[2]NPC扩充" && rnd() < 0.18) deps.push("Cherry.ExpandedPreconditionsUtility");
        if (rnd() < 0.08) deps.push({ id: "spacechase0.GenericModConfigMenu", req: false });
        if (rnd() < 0.05) deps.push("spacechase0.JsonAssets");
        if (cat === "[3]家具装饰" && rnd() < 0.2) deps.push("PeacefulEnd.AlternativeTextures");
        if (rnd() < 0.012) deps.push({ id: "Shockah.Kokoro", req: true });
        comps.push({
          id: sub ? `${idBase}.Part${c + 1}` : idBase,
          name: sub ? `${name} - ${["Code", "Assets", "Compat"][c - 1] ?? `Part ${c + 1}`}` : name,
          folder: multi > 1 ? `${name}/${sub ? `[${["CP", "AT", "FTM"][c - 1] ?? "CP"}] ${name}` : name}` : isCp ? `[CP] ${name}` : name.replace(/ /g, ""),
          kb: Math.round((cat === "[1]美化" ? 4000 : 400) * (0.2 + rnd() * 6)),
          config: rnd() < 0.55,
          i18n: hasI18n && !sub ? 6 + Math.floor(rnd() * 140) : 0,
          zh: loc === "builtin_i18n" ? (rnd() < 0.7 ? "full" : "partial") : loc === "overlay_translation" ? (rnd() < 0.5 ? "partial" : "full") : "none",
          cp: isCp && !sub ? CP : undefined,
          deps,
          sub,
          rawKeys: sub ? [pick(["Nexus:-1", "-1", "", "Nexus:null"])] : undefined,
          cjk: loc === "native_cn" || loc === "direct_content_cn",
          enabled: disabledSuite ? false : rnd() < 0.985,
        });
        manifests++;
      }
      const tagR = rnd();
      out.push({
        name,
        cat,
        author,
        ver,
        latest,
        tier,
        loc,
        nexus: rnd() < 0.9 ? String(nexusId++) : undefined,
        github: rnd() < 0.08 ? `${author}/${name.replace(/ /g, "")}` : undefined,
        fileId: hasUpdate ? 120000 + Math.floor(rnd() * 9000) : undefined,
        comps,
        load: Math.round(20 + rnd() * rnd() * 520),
        directCn: loc === "direct_content_cn",
        tags: tagR < 0.06 ? ["画质"] : tagR < 0.1 ? ["NPC"] : tagR < 0.13 ? ["待汉化"] : tagR < 0.15 ? ["测试中"] : undefined,
      });
    }
  }
  return out;
}

/** 星露谷风格英文 / 中文 i18n 词条池（用于词条对比与机翻预览）。 */
export const I18N_POOL: [string, string][] = [
  ["Hello @, welcome to Pelican Town!$h", "你好 @，欢迎来到鹈鹕镇！$h"],
  ["Have you visited the Junimo Woods yet?#$b#It is lovely.", "你去过祝尼魔森林了吗？#$b#那里很美。"],
  ["Take the cable car to %farm", "乘坐缆车前往 %farm"],
  ["The weather is perfect for fishing today.", "今天的天气非常适合钓鱼。"],
  ["I baked too many pies again...$s", "我又烤了太多馅饼……$s"],
  ["Thanks for the {{item}}! I love it.$h", "谢谢你的{{item}}！我太喜欢了。$h"],
  ["The mines get dangerous past level 80.", "矿井 80 层以下会变得很危险。"],
  ["Did you hear? A traveling merchant arrived.", "你听说了吗？来了一位旅行商人。"],
  ["Welcome to {{location}}!", "欢迎来到{{location}}！"],
  ["Enable Debug Mode", "启用调试模式"],
  ["Show crop growth timers", "显示作物生长计时"],
  ["Press {{key}} to open the menu.", "按 {{key}} 打开菜单。"],
  ["Your friendship with ^ has grown.", "你与 ^ 的友谊加深了。"],
  ["The festival begins at 9AM in the town square.", "节日将于上午 9 点在镇广场开始。"],
  ["I should get back to work.$u", "我该回去干活了。$u"],
  ["Sunberry Village is always bright this time of year.", "每年这个时候，阳莓村总是阳光明媚。"],
  ["The ferry leaves at dawn.", "渡船在黎明时分启航。"],
  ["Watch out for slimes near the river.", "小心河边的史莱姆。"],
  ["You received {{count}} gold.", "你获得了 {{count}} 金。"],
  ["The ridge is beautiful under the stars.", "星空下的山脊美极了。"],
  ["Want to grab a drink at the saloon later?$h", "晚点要不要去酒吧喝一杯？$h"],
  ["This shop is closed on Wednesdays.", "本店每周三休息。"],
  ["Gift taste: loved", "礼物喜好：最爱"],
  ["Automatically water crops each morning", "每天早晨自动浇灌作物"],
  ["A gentle breeze drifts through the valley.", "一阵微风吹过山谷。"],
  ["Rain is expected tomorrow.", "预计明天会下雨。"],
  ["My grandmother used to tell me stories about the Junimos.", "我奶奶以前常给我讲祝尼魔的故事。"],
  ["Do you need help with the harvest?", "收获需要帮忙吗？"],
  ["The lighthouse keeper hasn't been seen in days.", "灯塔看守人已经好几天没露面了。"],
  ["Config: max stack size", "配置：最大堆叠数量"],
];
