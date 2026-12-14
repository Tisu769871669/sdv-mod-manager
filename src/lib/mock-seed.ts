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
    name: "Content Patcher", cat: "[1]前置", author: "Pathoschild", ver: "2.8.0", latest: "2.9.1", tier: "framework",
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

  // ── V1.1 预览 / 快捷键演示：立绘包、Fashion Sense、Portraiture、礼物喜好 ──
  {
    name: "Seasonal Cute Characters (SCC)", cat: "[1]美化", author: "Poltergeister", ver: "3.4.1", tier: "cosmetic", loc: "untranslated",
    nexus: "5307", load: 410, tags: ["人物立绘"],
    comps: [{ id: "Poltergeister.SeasonalCuteCharacters", folder: "[CP] Seasonal Cute Characters", kb: 96400, config: true, cp: CP, enabled: false }],
  },
  {
    name: "Nyapu's Portraits", cat: "[1]美化", author: "Nyapu", ver: "1.9.0", tier: "cosmetic", loc: "untranslated",
    nexus: "8467", load: 150, tags: ["人物立绘"],
    comps: [{ id: "Nyapu.Portraits", folder: "[CP] Nyapu's Portraits", kb: 18800, cp: CP, enabled: false }],
  },
  {
    name: "Portraiture", cat: "[1]美化", author: "Platonymous", ver: "1.9.6", tier: "framework", loc: "builtin_i18n",
    nexus: "999", load: 180, tags: ["人物立绘"],
    comps: [{ id: "Platonymous.Portraiture", folder: "Portraiture", kb: 520, config: true, i18n: 8, zh: "full" }],
  },
  {
    name: "Fashion Sense", cat: "[1]前置", author: "PeacefulEnd", ver: "6.7.2", tier: "framework", loc: "builtin_i18n",
    nexus: "9969", github: "Floogen/FashionSense", load: 460,
    comps: [{ id: "PeacefulEnd.FashionSense", folder: "FashionSense", kb: 1980, config: true, i18n: 64, zh: "partial" }],
  },
  {
    name: "[FS] Lumi's Cozy Hairstyles", cat: "[1]美化", author: "Lumisteria", ver: "2.0.3", tier: "cosmetic", loc: "untranslated",
    nexus: "15320", load: 60, tags: ["穿搭"],
    comps: [{ id: "Lumisteria.FS.CozyHair", folder: "[FS] Lumi's Cozy Hairstyles", kb: 7400, cp: "PeacefulEnd.FashionSense", deps: ["PeacefulEnd.FashionSense"] }],
  },
  {
    name: "Gift Taste Helper", cat: "[1]功能性", author: "tstaples", ver: "2.13.0", tier: "normal", loc: "builtin_i18n",
    nexus: "229", load: 60,
    comps: [{ id: "tstaples.GiftTasteHelper", folder: "GiftTasteHelper", kb: 210, config: true, i18n: 14, zh: "full" }],
  },
];

const FILLER_CATS: { cat: string; count: number; tier: PriorityTier }[] = [
  { cat: "[1]功能性", count: 130, tier: "normal" },
  { cat: "[1]美化", count: 112, tier: "cosmetic" },
  { cat: "[2]NPC扩充", count: 88, tier: "normal" },
  { cat: "[3]家具装饰", count: 70, tier: "cosmetic" },
  { cat: "[1]前置", count: 24, tier: "framework" },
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

const CN_ADJ = ["温馨", "四季", "精致", "田园", "星光", "复古", "简约", "梦幻", "治愈", "丰收", "小镇", "森林"];
const CN_NOUN: Record<string, string[]> = {
  "[1]功能性": ["钓鱼助手", "自动收获", "背包整理", "任务提醒", "商店扩展", "机器增强", "日历标注", "社交助手"],
  "[1]美化": ["肖像重绘", "四季树木", "水面美化", "围栏重制", "界面主题", "服装合集", "发型包", "花卉重绘"],
  "[2]NPC扩充": ["新村民", "旅行商人", "花店老板", "面包师", "森林巫女", "渔夫一家", "流浪画家"],
  "[3]家具装饰": ["家具合集", "地毯包", "壁纸大全", "厨房家具", "庭院装饰", "床铺合集", "灯具合集"],
  "[1]前置": ["核心框架", "工具库"],
};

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
      if (loc === "native_cn") {
        const cn = `${pick(CN_ADJ)}${pick(CN_NOUN[cat] ?? CN_NOUN["[1]功能性"])}`;
        if (!used.has(cn)) {
          used.delete(name);
          name = cn;
          used.add(name);
        }
      }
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

// ─────────────────────────── V1.1 · 小白上手指南种子 ───────────────────────────

export interface GuideSeed {
  /** manifest.json Description（原文） */
  desc: string;
  /** 预置的 Nexus 简介（null = 需点击「拉取 Nexus 简介」） */
  nexus?: string | null;
  /** 预置的定制上手提示（会与通用规则提示合并去重） */
  tips?: string[];
  readme?: { file: string; text: string };
  note?: string;
}

/** 按 primary UniqueID 索引的指南种子。未命中的 Mod 使用按分类生成的通用描述。 */
export const GUIDE_SEEDS: Record<string, GuideSeed> = {
  "Pathoschild.ContentPatcher": {
    desc: "Loads content packs which edit game data, images, and maps without replacing XNB files.",
    nexus: "Content Patcher loads content packs that change the game's images, maps and data without replacing XNB files. Almost every [CP] mod needs it.",
    tips: ["游戏内按 F3 可开启 Content Patcher 调试模式，查看每张贴图被哪个内容包修改", "SMAPI 控制台输入 patch summary 可查看所有 [CP] 补丁是否生效"],
    readme: {
      file: "README.md",
      text: "# Content Patcher\n\nContent Patcher lets you change the game content without changing the game files.\n\n## Install\n1. Install the latest version of SMAPI.\n2. Unzip this mod into your Mods folder.\n3. Run the game using SMAPI.\n\n## Debug mode\nEnable EnableDebugFeatures in config.json, then press F3 in-game to open the texture debug overlay.\nUse the left/right control keys to cycle through textures.",
    },
  },
  "Pathoschild.LookupAnything": {
    desc: "View helpful information about anything in the game by pressing a key (F1 by default).",
    nexus: null,
    tips: ["鼠标指向任何物品 / NPC / 作物后按 F1，弹出详细信息（礼物喜好、成熟日期、掉落物）", "按 LeftShift + F1 打开全局搜索面板，可直接搜物品名"],
    readme: {
      file: "README.md",
      text: "# Lookup Anything\n\nLookup Anything shows a tooltip with useful info when you point at something and press F1.\n\n## Use\n- Point at an item, NPC, crop, machine or monster and press F1.\n- Press LeftShift + F1 to search for any item by name.\n- Scroll the lookup with the Up/Down keys.\n\n## Configure\nEdit config.json (or use Generic Mod Config Menu) to change the ToggleLookup / ToggleSearch keybinds.",
    },
    note: "按 F1 查物品喜好 / 作物成熟日；和 Gift Taste Helper 抢 F1，记得改键",
  },
  "tstaples.GiftTasteHelper": {
    desc: "Shows villager gift tastes when hovering over their birthday on the calendar or in the social tab.",
    nexus: "Hover over a villager's birthday on the calendar or their portrait in the social tab to see the gifts they love and like. Gifts you have already given are remembered automatically.",
    tips: ["打开日历或社交页，把鼠标悬停在 NPC 头像上即可看到礼物喜好", "按 F1 开关礼物提示（与 Lookup Anything 默认键冲突，建议改成 F2）"],
  },
  "Platonymous.Portraiture": {
    desc: "Allows you to use HD portraits and switch between installed portrait packs in-game.",
    nexus: "Portraiture lets you install several HD portrait packs at once and switch between them in-game. Dialogue boxes automatically use the HD portraits of the selected pack.",
    tips: ["进入游戏后按 P 键打开立绘切换菜单，左右箭头选择立绘包", "立绘包放在 Mods/Portraiture/Portraits/ 子目录下，无需额外 [CP] 前置"],
    readme: {
      file: "说明.txt",
      text: "【Portraiture 高清立绘框架】\n\n1. 把高清立绘包（如 HD Portraits）解压到 Mods/Portraiture/Portraits/ 目录。\n2. 进入存档后，按 P 键打开立绘菜单，左右切换已安装的立绘包。\n3. 在 config.json 中可修改 MenuKey（默认 P）。\n\n注意：与 Fashion Sense 默认 P 键冲突，建议把其中一个改成 O 或 K。",
    },
  },
  "PeacefulEnd.FashionSense": {
    desc: "A framework for adding custom hairstyles, accessories, hats, shirts, pants and sleeves.",
    nexus: "Fashion Sense is an outfit framework: install [FS] hair and clothing packs, then use the Hand Mirror in-game to mix and match without taking up vanilla clothing slots.",
    tips: ["在皮埃尔商店购买「手镜 Hand Mirror」，手持右键打开换装菜单", "也可以按 P 键直接打开快捷换装菜单（与 Portraiture 默认键冲突）"],
  },
  "Lumisteria.FS.CozyHair": {
    desc: "Twelve cozy hairstyles for Fashion Sense, with seasonal hair accessories.",
    tips: ["需要前置 Fashion Sense，在游戏内用手镜选择发型"],
  },
  "PeacefulEnd.AlternativeTextures": {
    desc: "Allows you to use custom textures on any compatible object, building, furniture and more.",
    nexus: "Alternative Textures (AT) gives buildings and furniture multiple switchable looks. Use the Paint Bucket from the carpenter's shop to change textures; multiple AT packs can coexist without conflicts.",
    tips: ["在罗宾木匠店购买「油漆桶 Paint Bucket」，手持点击建筑 / 家具即可切换贴图", "用「手术刀 Scissors」可以把贴图恢复为原版"],
  },
  "Elle.SeasonalBuildings": {
    desc: "Seasonal variants for farm buildings, compatible with Alternative Textures.",
    tips: ["AT 贴图包：用油漆桶点击农场建筑选择 Elle 的季节外观"],
  },
  "Siviruu.DSV": {
    desc: "Diverse Stardew Valley — new portraits and sprites for the townsfolk with a cohesive, diverse art style.",
    nexus: "DSV redraws the portraits and sprites of all townsfolk in a cohesive, more diverse art style. Each NPC can be toggled individually in config.json.",
  },
  "Poltergeister.SeasonalCuteCharacters": {
    desc: "Cute seasonal portraits and sprites for all villagers. Changes with every season!",
    nexus: "SCC gives every villager cute seasonal portraits and outfits that change automatically each season. It conflicts with other portrait packs such as DSV or Nyapu — pick one.",
  },
  "Nyapu.Portraits": {
    desc: "Anime-styled portraits for vanilla villagers.",
  },
  "Bouhm.NPCMapLocations": {
    desc: "Shows villager locations on the map and on a minimap.",
    tips: ["按 Tab 打开带 NPC 头像的大地图；小地图可拖动位置"],
  },
  "Pathoschild.ChestsAnywhere": {
    desc: "Access your chests from anywhere and organize them your way.",
    tips: ["按 B 打开任意箱子；可给箱子分类命名方便查找", "与 UI Info Suite 2 的日历快捷键 B 冲突，建议改其中一个"],
  },
  "Annosz.UiInfoSuite2": {
    desc: "Adds a lot of useful information to the user interface. A rewrite of the original UI Info Suite.",
    tips: ["界面会多出运气、天气、作物生长等小图标；在游戏菜单新增的选项页里逐项开关"],
  },
  "Pathoschild.TractorMod": {
    desc: "Lets you buy a tractor (and garage) to more efficiently work your fields.",
    tips: ["向罗宾购买拖拉机车库，之后按 Backspace 可随时召唤拖拉机"],
  },
  "CJBok.CheatsMenu": {
    desc: "Lets you configure many cheats in-game through a menu (press P).",
    tips: ["按 P 打开作弊菜单（当前已禁用；启用后会与 Portraiture 抢 P 键）"],
  },
  "Pathoschild.Automate": {
    desc: "Lets you automate crafting machines, fruit trees, and more by connecting them to chests.",
    tips: ["把机器紧挨着箱子摆放即可自动化：箱子自动供料、自动收货", "默认没有叠加层快捷键，可在「模组配置」里给 Toggle 绑定一个键"],
  },
  "FlashShifter.StardewValleyExpandedCP": {
    desc: "Stardew Valley Expanded adds 27 new NPCs, 60+ new locations, 250+ events and a reimagined world.",
    nexus: "Stardew Valley Expanded is the biggest Stardew expansion: 27 new NPCs, 60+ new maps, 250+ events and a reworked Pelican Town. A new save is recommended.",
    readme: {
      file: "Read Me.txt",
      text: "Stardew Valley Expanded\n\nREQUIRED: SMAPI, Content Patcher, Expanded Preconditions Utility, Farm Type Manager, SpaceCore.\n\n- Delete any older SVE folders before updating.\n- A new save is recommended but not required.\n- Frontier Farm and Grandpa's Farm are selectable in the farm type menu.",
    },
  },
  "Zhuria.ImmersiveFarm2Remastered": {
    desc: "A large, immersive farm map with lots of space for farming, foraging and decorating.",
    tips: ["农场地图需在新建存档时选择「标准农场」位置；已有存档更换会导致建筑错位"],
  },
};

// ─────────────────────────── V1.2 · 中文功能简介 / 更新日志种子 ───────────────────────────

export type SummaryZhSource = "manifest_cn" | "translated" | "user";

/** 按 display_name 预置的中文功能简介：一部分已机翻 / 手动编辑 / 原版中文，其余保持英文以便测试「一键译为中文」。 */
export const SUMMARY_ZH_SEEDS: Record<string, { zh: string; source: SummaryZhSource }> = {
  "Content Patcher": { source: "translated", zh: "星露谷绝大多数美化 / 扩展 Mod 的基础前置框架：读取 [CP] 内容包，在不覆盖原版 XNB 的前提下替换贴图、地图与数据。" },
  "Stardew Valley Expanded": { source: "translated", zh: "最大的星露谷扩展：新增 27 位 NPC、60+ 张新地图、250+ 剧情事件，并重做鹈鹕镇；建议新开存档体验。" },
  "Ridgeside Village": { source: "translated", zh: "在鹈鹕镇北侧山脚新增完整村庄「里村」，含 40+ 位新 NPC、特别订单、新任务与可攻略角色。" },
  "Automate": { source: "translated", zh: "把机器摆在箱子旁边即可全自动供料与收货，熔炉、酿酒桶、蜂房等统统解放双手。" },
  "Lookup Anything": { source: "user", zh: "按 F1 查看光标下任何东西的详细信息：村民礼物喜好、作物成熟日、机器剩余时间、动物心情等。" },
  "Gift Taste Helper": { source: "translated", zh: "悬停日历上村民的生日或社交页头像，即可查看他 / 她最爱和喜欢的礼物；已送过的礼物自动记录。" },
  "Portraiture": { source: "user", zh: "高清立绘框架：同时安装多套立绘包，游戏内按 P 随时切换，对话框自动使用所选高清头像。" },
  "Fashion Sense": { source: "translated", zh: "换装框架：安装 [FS] 发型 / 服装包后，用「手镜」打开换装菜单自由搭配，不占用原版服装槽位。" },
  "Diverse Stardew Valley (DSV)": { source: "translated", zh: "以统一且更多元的画风重绘全镇居民立绘与行走图，可在 config.json 中为每位 NPC 单独开关。" },
  "Seasonal Cute Characters (SCC)": { source: "translated", zh: "为全部村民绘制可爱的季节立绘与服装，四季自动切换；与 DSV、Nyapu 等立绘包互斥。" },
  "多角恋甜蜜 Polyamory Sweet": { source: "manifest_cn", zh: "允许同时与多位村民结婚并共同生活，含全新多人婚礼、日常对话与家庭事件。" },
  "Mister Ginger (Cat NPC) 汉化": { source: "manifest_cn", zh: "为橘猫 NPC「金吉先生」提供完整中文对话与事件文本。" },
  "里村 Ridgeside Village 简体中文汉化": { source: "manifest_cn", zh: "里村 Ridgeside Village 的完整简体中文汉化，含全部对话、事件与任务文本。" },
};

/** 已知英文简介 → 中文译文（Mock 机翻查表；未命中时按分类生成通顺的中文概述） */
export const SUMMARY_TRANSLATIONS: Record<string, string> = {
  "Alternative Textures": "让建筑、家具等拥有多套可切换外观：在罗宾木匠店买「油漆桶」点击即可换贴图，多个 AT 包可共存。",
  "Chests Anywhere": "随时随地按 B 打开任意箱子，并可给箱子命名、分类，整理仓库更轻松。",
  "UI Info Suite 2": "在界面上增加运气、天气、作物成熟、礼物喜好等实用小图标，可在游戏菜单逐项开关。",
  "NPC Map Locations": "在大地图和小地图上实时显示村民位置，按 Tab 打开带头像的地图。",
  "Tractor Mod": "向罗宾购买拖拉机车库，随时召唤拖拉机高效耕地、浇水、收割。",
  "CJB Cheats Menu": "游戏内按 P 打开作弊菜单：调时间、改天气、无限体力、瞬间成熟等。",
  "CJB Item Spawner": "按 I 打开物品生成菜单，可直接获取游戏内任意物品。",
  "Generic Mod Config Menu": "在游戏内为其他 Mod 提供统一的图形化设置菜单，无需手改 config.json。",
  "SpaceCore": "多个大型 Mod 依赖的通用前置框架，提供新技能、自定义事件等底层能力。",
  "Farm Type Manager (FTM)": "前置框架：按规则在地图上自动生成可采集物、矿石与怪物，SVE 等扩展必需。",
  "Seasonal Villager Outfits": "为村民换上随季节变化的服装，春夏秋冬各有不同造型。",
  "Grandpa's Farm": "SVE 附带的「爷爷的农场」地图：经典布局，带有可修复的旧建筑与隐藏区域。",
  "Frontier Farm": "SVE 附带的「边境农场」地图：超大开阔农田，适合大规模种植。",
  "East Scarp": "在鹈鹕镇东侧新增海边小镇「东斯卡普」，含多位新 NPC、剧情与可攻略角色。",
  "Sunberry Village": "新增热带风情的「阳莓村」，含新 NPC、商店、节日与完整剧情线。",
  "Better Crafting": "重做制作菜单：支持搜索、收藏、分类与从附近箱子直接取材料制作。",
  "Better Junimos": "强化收集箱精灵：可帮你种植、浇水、施肥，并可升级工作范围。",
  "Immersive Farm 2 Remastered": "超大沉浸式农场地图，拥有大量种植、采集与装饰空间。",
  "Vintage Interface v2": "复古棕色系界面主题，替换菜单、对话框与背包贴图。",
};

const CAT_ZH: Record<string, string[]> = {
  "[1]前置": ["前置框架 Mod，其他 Mod 依赖它运行，请保持启用。", "为其他 Mod 提供底层接口的依赖库，本身不增加游戏内容。"],
  "[1]美化": ["以清新统一的画风重绘游戏部分贴图，让画面更耐看。", "重绘作物、建筑或界面贴图，整体色调更柔和温暖。", "季节感更强的贴图替换包，春夏秋冬各有不同外观。"],
  "[1]功能性": ["增加便利的生活质量功能，让日常种田、整理与查询更省心。", "在界面上补充实用信息提示，省去反复查攻略的麻烦。", "简化重复操作的小工具，可在模组配置中按需开关。"],
  "[2]NPC扩充": ["新增可互动的村民 NPC，含专属对话、事件与好感剧情。", "新增一位可攻略角色，拥有完整的心事件与婚后对话。", "为镇上新增一户居民，带有日程、礼物喜好与节日对话。"],
  "[3]家具装饰": ["新增一批风格统一的家具与装饰品，可在商店购买布置家园。", "新增田园风家具套组，可在罗宾或家具目录中购买。"],
  "[2]农场地图": ["替换农场或农场建筑的自定义地图。"],
};

function catPhrase(name: string, category: string): string {
  const list = CAT_ZH[category] ?? ["为星露谷增添新的内容与玩法。"];
  let h = 0;
  for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) >>> 0;
  return list[h % list.length];
}

/** Mock 机翻：英文简介 → 中文功能简介 */
export function mockTranslateSummary(name: string, category: string): string {
  return SUMMARY_TRANSLATIONS[name] ?? catPhrase(name, category);
}

/** 原生中文 Mod（manifest 即中文）的中文描述 */
export function mockNativeCnSummary(name: string, category: string): string {
  return `${catPhrase(name, category)}（作者原版中文）`;
}

export interface ChangelogSeed {
  source: "nexus_graphql" | "github_release" | "nexus_rest";
  /** 新 → 旧；bullets 为 [英文, 中文] */
  entries: { version: string; daysAgo: number; bullets: [string, string][] }[];
  /** 预置已翻译 */
  translated?: boolean;
}

export const CHANGELOG_SEEDS: Record<string, ChangelogSeed> = {
  "Stardew Valley Expanded": {
    source: "nexus_graphql",
    entries: [
      {
        version: "1.15.12",
        daysAgo: 2,
        bullets: [
          ["Fixed Claire's 8-heart event not triggering on rainy days.", "修复雨天无法触发 Claire 8 心事件的问题。"],
          ["Fixed a crash when entering the Highlands at night with Farm Type Manager 1.24.", "修复搭配 Farm Type Manager 1.24 时夜间进入高地会崩溃的问题。"],
          ["Updated Galdora map tile properties for Stardew Valley 1.6.15 compatibility.", "更新 Galdora 地图图块属性，兼容星露谷 1.6.15。"],
          ["Rebalanced sell prices of Fable Reef forage items.", "重新平衡寓言礁采集物的售价。"],
          ["Morris now has a new event after completing the Joja route.", "完成 Joja 路线后 Morris 新增一段专属事件。"],
        ],
      },
    ],
  },
  "Content Patcher": {
    source: "github_release",
    entries: [
      {
        version: "2.9.1",
        daysAgo: 6,
        bullets: [
          ["Fixed error loading content packs that use the {{Random}} token inside When conditions.", "修复在 When 条件中使用 {{Random}} 令牌的内容包加载报错。"],
          ["Fixed `patch summary` omitting some map edits.", "修复 `patch summary` 命令遗漏部分地图修改的问题。"],
        ],
      },
      {
        version: "2.9.0",
        daysAgo: 20,
        bullets: [
          ["Added support for conditional warps in EditMap patches.", "EditMap 补丁新增条件传送点支持。"],
          ["Added the {{ModId}} token for content packs.", "内容包新增 {{ModId}} 令牌。"],
          ["Improved load performance for large content packs by ~15%.", "大型内容包加载性能提升约 15%。"],
        ],
      },
      {
        version: "2.8.1",
        daysAgo: 41,
        bullets: [
          ["Fixed compatibility with SMAPI 4.5.", "修复与 SMAPI 4.5 的兼容性。"],
          ["Updated translations (thanks to contributors!).", "更新多语言翻译（感谢贡献者！）。"],
        ],
      },
    ],
  },
};

/** 通用更新日志词条池（拉取未缓存的 Mod 时按哈希挑选） */
export const CHANGELOG_POOL: [string, string][] = [
  ["Fixed compatibility with Stardew Valley 1.6.15.", "修复与星露谷 1.6.15 的兼容性。"],
  ["Fixed a rare crash when loading a save.", "修复读档时偶发的崩溃。"],
  ["Added Chinese and Korean translations.", "新增中文与韩文翻译。"],
  ["Improved performance when many items are on screen.", "画面物品较多时的性能优化。"],
  ["Added a config option to disable the HUD icon.", "新增可关闭 HUD 图标的配置项。"],
  ["Fixed incorrect sprite offsets in winter.", "修复冬季贴图偏移错误。"],
  ["Updated Generic Mod Config Menu integration.", "更新与 Generic Mod Config Menu 的集成。"],
  ["Fixed multiplayer sync issues for farmhands.", "修复联机农场帮手的同步问题。"],
  ["Rebalanced prices and recipes.", "重新平衡价格与配方。"],
  ["Removed debug logging spam from the SMAPI console.", "移除 SMAPI 控制台中多余的调试日志。"],
];

/** 汉化包对应本体更新的配套说明（按汉化包名称） */
export const CHANGELOG_NOTES: Record<string, string> = {
  "SVE 简体中文汉化修正补丁": "汉化已同步 1.15.12：补全 Morris 新事件与 Galdora 新对话，修正 3 处错译",
  "UI Info Suite 2 中文补全": "补全 2.3.7 新增的 6 条设置项中文",
};

// ─────────────────────────── V1.1.1 · N 网在线检索目录（Mock） ───────────────────────────

export interface NexusTransSeed {
  id: string;
  name: string;
  author: string;
  ver: string;
  kind: "nexus_overlay" | "standalone_mod";
  summary: string;
  endorse: number;
  conf: number;
  reason: string;
  fileId: number;
  fileName: string;
  days: number;
}

export interface NexusCatalogSeed {
  id: string;
  name: string;
  author: string;
  ver: string;
  summary: string;
  /** 中文检索别名（模拟 Rust 端本地中文关键词映射） */
  zh: string;
  endorse: number;
  downloads: number;
  days: number;
  noThumb?: boolean;
  mainFileId: number;
  mainKb: number;
  extraFiles?: { name: string; cat: "OPTIONAL" | "MISCELLANEOUS" | "OLD_VERSION"; ver: string; kb: number }[];
  trans?: NexusTransSeed[];
}

export const NEXUS_CATALOG: NexusCatalogSeed[] = [
  {
    id: "1063", name: "Automate", author: "Pathoschild", ver: "2.3.3", zh: "自动化 机器 箱子 自动收获",
    summary: "Place a chest next to machines (like a furnace, cheese press, bee house, etc), and the machines will automatically pull raw items from the chest and push processed items into it.",
    endorse: 128400, downloads: 4_210_300, days: 6, mainFileId: 132201, mainKb: 690,
    extraFiles: [{ name: "Automate 2.3.2", cat: "OLD_VERSION", ver: "2.3.2", kb: 688 }],
    trans: [
      { id: "17702", name: "Automate 自动化 简体中文汉化", author: "星露谷汉化组", ver: "2.3.3-zh.1", kind: "nexus_overlay", summary: "完整汉化 i18n/zh.json（含 GMCM 配置菜单与机器名称）", endorse: 2140, conf: 0.94, reason: "nexus_search_cn", fileId: 132240, fileName: "Automate_zh_2.3.3.zip", days: 4 },
      { id: "18110", name: "[CP] Automate Chinese", author: "Translator", ver: "2.2.0", kind: "standalone_mod", summary: "Chinese translation (reverse dependency)", endorse: 180, conf: 0.66, reason: "reverse_dependency_cn", fileId: 120880, fileName: "Automate Chinese-18110-2-2-0.zip", days: 220 },
    ],
  },
  {
    id: "3753", name: "Stardew Valley Expanded", author: "FlashShifter", ver: "1.15.12", zh: "星露谷扩展 SVE 扩展 大型扩展 新NPC",
    summary: "A fan-made expansion for Stardew Valley featuring 27 new NPCs, 60+ new locations, 250+ new events, and much more.",
    endorse: 412300, downloads: 9_880_400, days: 12, mainFileId: 132010, mainKb: 196_220,
    extraFiles: [
      { name: "SVE Optional - Fish & Forage", cat: "OPTIONAL", ver: "1.15.12", kb: 2_400 },
      { name: "Stardew Valley Expanded 1.15.11", cat: "OLD_VERSION", ver: "1.15.11", kb: 195_800 },
    ],
    trans: [
      { id: "21800", name: "SVE 星露谷扩展 简体中文汉化", author: "鹈鹕镇翻译社", ver: "1.15.12-zh.1", kind: "nexus_overlay", summary: "全 27 位 NPC 对话、事件与物品描述完整汉化；同步 1.15.12", endorse: 8920, conf: 0.97, reason: "nexus_search_cn", fileId: 132050, fileName: "SVE_zh_1.15.12.zip", days: 9 },
      { id: "19900", name: "SVE Chinese (Legacy)", author: "SDV-CN", ver: "1.14.0", kind: "nexus_overlay", summary: "旧版 SVE 汉化，未适配 1.15", endorse: 1420, conf: 0.58, reason: "name_match_cn", fileId: 109900, fileName: "SVE_zh_1.14.zip", days: 410 },
    ],
  },
  {
    id: "541", name: "Lookup Anything", author: "Pathoschild", ver: "1.47.0", zh: "查看 查询 信息 礼物喜好",
    summary: "See live info about whatever's under your cursor when you press F1. Learn a villager's favourite gifts, when a crop will be ready, how long a fence will last, why your farm animals are unhappy, and more.",
    endorse: 156000, downloads: 5_102_000, days: 3, mainFileId: 131560, mainKb: 1_780,
  },
  {
    id: "1915", name: "Content Patcher", author: "Pathoschild", ver: "2.9.1", zh: "内容补丁 前置 CP",
    summary: "Loads content packs which change the game's images and data without replacing XNB files.",
    endorse: 201000, downloads: 8_900_000, days: 14, mainFileId: 131544, mainKb: 2_860,
  },
  {
    id: "19508", name: "Cornucopia - More Crops", author: "Cornucopia Team", ver: "2.1.3", zh: "作物 更多作物 种田",
    summary: "Adds over 100 new crops, fruit trees and artisan goods in a vanilla-friendly style.",
    endorse: 23100, downloads: 610_000, days: 30, mainFileId: 128800, mainKb: 24_080,
    trans: [{ id: "20311", name: "Cornucopia 更多作物 汉化", author: "Yuki", ver: "2.1.3", kind: "nexus_overlay", summary: "全部作物与工匠物品名称、描述汉化", endorse: 640, conf: 0.9, reason: "nexus_search_cn", fileId: 128866, fileName: "Cornucopia_zh_2.1.3.zip", days: 26 }],
  },
  {
    id: "21414", name: "Ferngill Simple Economy", author: "paulsteele", ver: "1.9.3", zh: "经济 物价 市场",
    summary: "Adds a dynamic economy: prices of items change based on supply and demand.",
    endorse: 9800, downloads: 260_000, days: 40, mainFileId: 127700, mainKb: 980,
  },
  {
    id: "1531", name: "Immersive Farm 2 Remastered", author: "Zhuria", ver: "3.2.0", zh: "农场地图 沉浸式 大农场",
    summary: "A large, immersive farm map with lots of space for farming, foraging and decorating.",
    endorse: 31000, downloads: 1_020_000, days: 120, mainFileId: 118800, mainKb: 22_400,
  },
  {
    id: "9969", name: "Fashion Sense", author: "PeacefulEnd", ver: "6.7.2", zh: "时装 换装 发型 穿搭",
    summary: "A framework for adding custom hairstyles, accessories, hats, shirts, pants, sleeves and shoes.",
    endorse: 41000, downloads: 1_550_000, days: 21, mainFileId: 130020, mainKb: 1_980,
  },
  {
    id: "26012", name: "Farm Automation Helper", author: "Moonslime", ver: "0.9.1", zh: "自动化 农场 助手", noThumb: true,
    summary: "Adds a handful of automation-friendly machines that work great with Automate.",
    endorse: 310, downloads: 8_200, days: 2, mainFileId: 133002, mainKb: 420,
  },
  {
    id: "23001", name: "Automate Compatibility Pack", author: "Shockah", ver: "1.2.0", zh: "自动化 兼容",
    summary: "Makes machines from popular expansions compatible with Automate.",
    endorse: 1820, downloads: 61_000, days: 55, mainFileId: 125501, mainKb: 120,
  },
  {
    id: "4697", name: "Vintage Interface v2", author: "Lunastre", ver: "2.3.0", zh: "UI 界面 美化 复古",
    summary: "A vintage brown recolor of the game's interface.",
    endorse: 27000, downloads: 900_000, days: 300, mainFileId: 101010, mainKb: 6_800,
  },
  {
    id: "5098", name: "Generic Mod Config Menu", author: "spacechase0", ver: "1.15.1", zh: "配置菜单 GMCM 设置",
    summary: "Adds an in-game UI to edit other mods' config options (for mods which support it).",
    endorse: 98000, downloads: 4_700_000, days: 18, mainFileId: 128870, mainKb: 640,
  },
];
