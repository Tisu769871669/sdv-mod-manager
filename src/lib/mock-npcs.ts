// Mock 后端 · V1.3 NPC 图鉴与美化改动透视假数据（动态联动 state.suites 启停状态与 state.assets 预览图）

import type {
  NpcBackstageKind,
  ModSuite,
  NpcAvatarRef,
  NpcDetailRequest,
  NpcDetailResponse,
  NpcEditCategoryGroup,
  NpcEditCounts,
  NpcEditKind,
  NpcListResponse,
  NpcLookCandidatesResponse,
  NpcLookCleanedChoice,
  NpcLookHdFolderSummary,
  NpcLookHdOptionView,
  NpcLookHdWarning,
  NpcLookNpcSummary,
  NpcLookOptionView,
  NpcLookSetSummary,
  NpcLookStatus,
  NpcLookSummaryResponse,
  NpcModEditItem,
  NpcSummaryCard,
  PreviewAssetItem,
} from "./ipc-types";
import { portraitSheetSvg } from "./mock-extras";
import { LONG_ZH, NO_SPACE, stressEnabled } from "./mock-stress";

export interface MockAssetSpecSink {
  set(
    key: string,
    spec: {
      suite_key: string;
      kind: string;
      group: string;
      subject: string;
      variant: string;
      pixel: boolean;
    },
  ): unknown;
}

interface VanillaSeed {
  id: string;
  name_en: string;
  name_zh: string;
  giftable: boolean;
}

/** 与 Rust 端 src-tauri/src/npc.rs 保持一致的 46 位统一原版角色名单 */
const VANILLA_SEEDS: VanillaSeed[] = [
  { id: "Abigail", name_en: "Abigail", name_zh: "阿比盖尔", giftable: true },
  { id: "Haley", name_en: "Haley", name_zh: "海莉", giftable: true },
  { id: "Sebastian", name_en: "Sebastian", name_zh: "塞巴斯蒂安", giftable: true },
  { id: "Leah", name_en: "Leah", name_zh: "莉亚", giftable: true },
  { id: "Shane", name_en: "Shane", name_zh: "谢恩", giftable: true },
  { id: "Penny", name_en: "Penny", name_zh: "潘妮", giftable: true },
  { id: "Alex", name_en: "Alex", name_zh: "亚历克斯", giftable: true },
  { id: "Sam", name_en: "Sam", name_zh: "山姆", giftable: true },
  { id: "Elliott", name_en: "Elliott", name_zh: "艾利欧特", giftable: true },
  { id: "Emily", name_en: "Emily", name_zh: "艾米丽", giftable: true },
  { id: "Harvey", name_en: "Harvey", name_zh: "哈维", giftable: true },
  { id: "Maru", name_en: "Maru", name_zh: "玛鲁", giftable: true },
  { id: "Caroline", name_en: "Caroline", name_zh: "卡洛琳", giftable: true },
  { id: "Robin", name_en: "Robin", name_zh: "罗宾", giftable: true },
  { id: "Wizard", name_en: "Wizard", name_zh: "法师", giftable: true },
  { id: "Sandy", name_en: "Sandy", name_zh: "桑迪", giftable: true },
  { id: "Jas", name_en: "Jas", name_zh: "贾斯", giftable: true },
  { id: "Clint", name_en: "Clint", name_zh: "克林特", giftable: true },
  { id: "Demetrius", name_en: "Demetrius", name_zh: "德米特里厄斯", giftable: true },
  { id: "Dwarf", name_en: "Dwarf", name_zh: "矮人", giftable: true },
  { id: "Evelyn", name_en: "Evelyn", name_zh: "艾芙琳", giftable: true },
  { id: "George", name_en: "George", name_zh: "乔治", giftable: true },
  { id: "Gus", name_en: "Gus", name_zh: "格斯", giftable: true },
  { id: "Jodi", name_en: "Jodi", name_zh: "乔迪", giftable: true },
  { id: "Kent", name_en: "Kent", name_zh: "肯特", giftable: true },
  { id: "Krobus", name_en: "Krobus", name_zh: "科罗布斯", giftable: true },
  { id: "Leo", name_en: "Leo", name_zh: "雷欧", giftable: true },
  { id: "Lewis", name_en: "Lewis", name_zh: "刘易斯", giftable: true },
  { id: "Linus", name_en: "Linus", name_zh: "莱纳斯", giftable: true },
  { id: "Marnie", name_en: "Marnie", name_zh: "玛妮", giftable: true },
  { id: "Pam", name_en: "Pam", name_zh: "潘姆", giftable: true },
  { id: "Pierre", name_en: "Pierre", name_zh: "皮埃尔", giftable: true },
  { id: "Vincent", name_en: "Vincent", name_zh: "文森特", giftable: true },
  { id: "Willy", name_en: "Willy", name_zh: "威利", giftable: true },
  { id: "Marlon", name_en: "Marlon", name_zh: "马龙", giftable: false },
  { id: "Gil", name_en: "Gil", name_zh: "吉尔", giftable: false },
  { id: "Gunther", name_en: "Gunther", name_zh: "冈瑟", giftable: false },
  { id: "Morris", name_en: "Morris", name_zh: "莫里斯", giftable: false },
  { id: "Bouncer", name_en: "Bouncer", name_zh: "保镖", giftable: false },
  { id: "Henchman", name_en: "Henchman", name_zh: "哥布林仆从", giftable: false },
  { id: "Birdie", name_en: "Birdie", name_zh: "贝蒂", giftable: false },
  { id: "ProfessorSnail", name_en: "Professor Snail", name_zh: "蜗牛教授", giftable: false },
  { id: "Fizz", name_en: "Fizz", name_zh: "菲兹", giftable: false },
  { id: "Governor", name_en: "Governor", name_zh: "州长", giftable: false },
  { id: "Qi", name_en: "Mr. Qi", name_zh: "齐先生", giftable: false },
  { id: "Grandpa", name_en: "Grandpa", name_zh: "爷爷", giftable: false },
];

interface CustomNpcSeed {
  id: string;
  name_en: string;
  name_zh: string | null;
  source_nexus_or_uid: string;
  giftable: boolean;
  /** 剧情 / 幕后角色演示（对应后端 backstage_kind） */
  backstage?: NpcBackstageKind;
}

const CUSTOM_SEEDS: CustomNpcSeed[] = [
  // SVE 新增角色
  { id: "Sophia", name_en: "Sophia", name_zh: "索菲亚", source_nexus_or_uid: "3753", giftable: true },
  { id: "Claire", name_en: "Claire", name_zh: "克莱尔", source_nexus_or_uid: "3753", giftable: true },
  { id: "Olivia", name_en: "Olivia", name_zh: "奥莉薇亚", source_nexus_or_uid: "3753", giftable: true },
  { id: "Victor", name_en: "Victor", name_zh: "维克多", source_nexus_or_uid: "3753", giftable: true },
  { id: "Lance", name_en: "Lance", name_zh: "兰斯", source_nexus_or_uid: "3753", giftable: true },
  { id: "Camilla", name_en: "Camilla", name_zh: "卡米拉", source_nexus_or_uid: "3753", giftable: false },
  { id: "Apples", name_en: "Apples", name_zh: "苹果儿", source_nexus_or_uid: "3753", giftable: true },
  // 里村 Ridgeside Village 新增角色
  { id: "Alissa", name_en: "Alissa", name_zh: "艾莉莎", source_nexus_or_uid: "7286", giftable: true },
  { id: "Ysabelle", name_en: "Ysabelle", name_zh: "伊莎贝尔", source_nexus_or_uid: "7286", giftable: true },
  { id: "Shiro", name_en: "Shiro", name_zh: "史郎", source_nexus_or_uid: "7286", giftable: true },
  { id: "Jio", name_en: "Jio", name_zh: "吉奥", source_nexus_or_uid: "7286", giftable: true },
  { id: "June", name_en: "June", name_zh: "琼恩", source_nexus_or_uid: "7286", giftable: true },
  { id: "Philip", name_en: "Philip", name_zh: "菲利普", source_nexus_or_uid: "7286", giftable: true },
  { id: "Richard", name_en: "Richard", name_zh: "理查德", source_nexus_or_uid: "7286", giftable: true },
  // 东斯卡普 East Scarp 新增角色
  { id: "Aideen", name_en: "Aideen", name_zh: "艾蒂安", source_nexus_or_uid: "5787", giftable: true },
  { id: "Juliet", name_en: "Juliet", name_zh: "朱丽叶", source_nexus_or_uid: "10889", giftable: true },
  // 阳莓村 Sunberry Village 新增角色（含内部 ID 带后缀、无独立译名回落演示）
  { id: "AminaSBV", name_en: "Amina", name_zh: "阿米娜", source_nexus_or_uid: "11092", giftable: true },
  { id: "DialaSBV", name_en: "Diala", name_zh: null, source_nexus_or_uid: "11092", giftable: true },
  // 仅存在于已停用模组中的新增角色演示
  { id: "ArthurIF2", name_en: "Arthur", name_zh: "亚瑟（旧农场看守）", source_nexus_or_uid: "1531", giftable: false },
  // 剧情 / 幕后角色演示：图鉴默认不显示，打开「显示剧情/幕后角色」才出现
  { id: "RelicSpirit", name_en: "???", name_zh: null, source_nexus_or_uid: "7286", giftable: false, backstage: "hidden_npc" },
  { id: "TreehouseGirl", name_en: "???", name_zh: null, source_nexus_or_uid: "7286", giftable: false, backstage: "hidden_npc" },
  { id: "AlanaAvis", name_en: "AlanaAvis", name_zh: null, source_nexus_or_uid: "3753", giftable: true, backstage: "story_actor" },
  { id: "Ebb", name_en: "Ebb", name_zh: null, source_nexus_or_uid: "5787", giftable: true, backstage: "story_actor" },
];

// ── 压力数据：300+ 人（贴近真实 341 人：原版 46 + 模组新增 295），验证虚拟滚动与头像懒加载 ──
// 开启方式：全局极端数据（?stress / localStorage sdv.mock.stress=1），或只开角色压力数据（?npcstress / localStorage sdv.mock.npcStress=1）
function npcStressEnabled(): boolean {
  if (stressEnabled()) return true;
  try {
    if (typeof location !== "undefined" && new URLSearchParams(location.search).has("npcstress")) return true;
    return typeof localStorage !== "undefined" && localStorage.getItem("sdv.mock.npcStress") === "1";
  } catch {
    return false;
  }
}

const STRESS_SOURCES: [string, number][] = [
  ["3753", 41], // SVE：加上上面 7 人共 48
  ["7286", 54], // 里村：加上上面 6 人共 60
  ["5787", 22], // 东斯卡普
  ["11092", 38], // 阳莓村
  ["10889", 24],
  ["9312", 30],
  ["19834", 26],
  ["20750", 18],
  ["29007", 24], // 超长中文名模组（仅 ?stress 时存在，不存在的来源会被跳过）
];
const SYL = ["Al", "Bri", "Cas", "Dor", "El", "Fen", "Gal", "Hal", "Ix", "Jun", "Kel", "Lor", "Mae", "Nor", "Os", "Per", "Quin", "Ros", "Sil", "Tam", "Ul", "Vel", "Wyn", "Yar", "Zan"];
const END = ["a", "en", "ia", "or", "us", "ette", "wyn", "ric", "elle", "o", "an", "is"];
const ZH1 = ["阿", "贝", "卡", "黛", "艾", "菲", "格", "海", "伊", "珍", "凯", "洛", "梅", "诺", "奥", "佩", "昆", "罗", "希", "塔", "乌", "薇", "温", "雅", "赞"];
const ZH2 = ["娜", "恩", "雅", "尔", "斯", "特", "温", "瑞", "儿", "欧", "安", "丝"];

function stressSeeds(): CustomNpcSeed[] {
  const out: CustomNpcSeed[] = [];
  let i = 0;
  for (const [src, n] of STRESS_SOURCES) {
    for (let k = 0; k < n; k++, i++) {
      const a = i % SYL.length;
      const b = Math.floor(i / SYL.length) % END.length;
      let en = `${SYL[a]}${END[b]}`;
      let zh: string | null = `${ZH1[a]}${ZH2[b]}`;
      if (i % 11 === 3) zh = null; // 无中文译名，回落英文
      if (i === 7) en = NO_SPACE; // 超长无空格英文名
      if (i === 8) zh = LONG_ZH; // 超长中文名
      out.push({ id: `MockNpc${String(i).padStart(3, "0")}`, name_en: en, name_zh: zh, source_nexus_or_uid: src, giftable: i % 6 !== 0 });
    }
  }
  return out;
}

/** 压力数据里的一部分角色：被立绘包美化、或两个模组抢日程（冲突） */
function stressExtras(npcId: string): RawRule[] {
  const m = /^MockNpc(\d+)$/.exec(npcId);
  if (!m) return [];
  const i = Number(m[1]);
  const rules: RawRule[] = [];
  if (i % 5 === 0)
    rules.push({
      suiteMatcher: "8762",
      kind: "portrait",
      actions: ["EditImage"],
      targets: [`Portraits/${npcId}`],
      summary: "替换默认立绘",
      priority: "High",
      priorityRank: 100,
      frameworkRank: 1,
      isConditional: false,
      conditionNote: null,
      variants: [{ rel: `assets/Portraits/${npcId}_DSV.png`, label: `${npcId} · DSV`, hd: true, sheet: true }],
    });
  if (i % 9 === 4)
    rules.push({
      suiteMatcher: "20750",
      kind: "schedule",
      actions: ["Load"],
      targets: [`Characters/schedules/${npcId}`],
      loadTargets: [`characters/schedules/${npcId.toLowerCase()}`],
      summary: "修改每日行动日程",
      priority: "Default",
      priorityRank: 0,
      frameworkRank: 1,
      isConditional: false,
      conditionNote: null,
    });
  return rules;
}

const KIND_META: { kind: NpcEditKind; label_zh: string; is_rough: boolean }[] = [
  { kind: "portrait", label_zh: "立绘", is_rough: false },
  { kind: "appearance", label_zh: "外观（行走图）", is_rough: false },
  { kind: "dialogue", label_zh: "对话", is_rough: false },
  { kind: "schedule", label_zh: "日程", is_rough: false },
  { kind: "character_data", label_zh: "角色数据", is_rough: false },
  { kind: "gift_tastes", label_zh: "礼物喜好", is_rough: false },
  { kind: "events", label_zh: "事件", is_rough: true },
];

interface RawRule {
  suiteMatcher: string;
  kind: NpcEditKind;
  actions: string[];
  targets: string[];
  loadTargets?: string[];
  summary: string;
  priority: string;
  priorityRank: number;
  frameworkRank: number;
  isConditional: boolean;
  conditionNote: string | null;
  variants?: { rel: string; label: string; hd?: boolean; sheet?: boolean }[];
}

function findSuiteByHint(suites: ModSuite[], hint: string): ModSuite | undefined {
  return suites.find(
    (s) =>
      s.nexus_mod_id === hint ||
      s.suite_key === hint ||
      s.primary_unique_id.toLowerCase() === hint.toLowerCase(),
  );
}

function emptyCounts(): NpcEditCounts {
  return {
    portrait: 0,
    appearance: 0,
    dialogue: 0,
    schedule: 0,
    character_data: 0,
    gift_tastes: 0,
    events: 0,
  };
}

function bumpCount(c: NpcEditCounts, kind: NpcEditKind) {
  if (kind === "portrait") c.portrait += 1;
  else if (kind === "appearance") c.appearance += 1;
  else if (kind === "dialogue") c.dialogue += 1;
  else if (kind === "schedule") c.schedule += 1;
  else if (kind === "character_data") c.character_data += 1;
  else if (kind === "gift_tastes") c.gift_tastes += 1;
  else if (kind === "events") c.events += 1;
}

/** 为指定角色构造贴近真实 446 模组环境的规则集合（含多立绘竞争、Load 冲突、按条件生效、已停用模组） */
function rulesForNpc(npcId: string, isVanilla: boolean, sourceHint: string | null): RawRule[] {
  const rules: RawRule[] = [];

  if (!isVanilla && sourceHint) {
    // 模组新增角色：本体模组负责基础定义、立绘、外观、对话、日程、礼物喜好与剧情事件
    rules.push(
      {
        suiteMatcher: sourceHint,
        kind: "portrait",
        actions: ["Load"],
        targets: [`Portraits/${npcId}`, `Portraits/${npcId}_Winter`],
        loadTargets: [`portraits/${npcId.toLowerCase()}`],
        summary: "载入初始默认、冬季立绘",
        priority: "Low",
        priorityRank: -100,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
        variants: [
          { rel: `assets/Portraits/${npcId}.png`, label: npcId, sheet: true },
          { rel: `assets/Portraits/${npcId}_Winter.png`, label: `${npcId} · 冬季`, sheet: true },
        ],
      },
      {
        suiteMatcher: sourceHint,
        kind: "appearance",
        actions: ["Load"],
        targets: [`Characters/${npcId}`, `Characters/${npcId}_Winter`],
        loadTargets: [`characters/${npcId.toLowerCase()}`],
        summary: "载入初始默认、冬季行走图外观",
        priority: "Low",
        priorityRank: -100,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
        variants: [{ rel: `assets/Characters/${npcId}.png`, label: `${npcId} 行走图`, sheet: false }],
      },
      {
        suiteMatcher: sourceHint,
        kind: "character_data",
        actions: ["EditData"],
        targets: ["Data/Characters"],
        summary: "新增角色定义（显示名、生日、住处位置、可结婚设定）",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: sourceHint,
        kind: "dialogue",
        actions: ["Load"],
        targets: [`Characters/Dialogue/${npcId}`, `Characters/Dialogue/MarriageDialogue${npcId}`],
        loadTargets: [`characters/dialogue/${npcId.toLowerCase()}`],
        summary: "修改日常与婚后对话",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: sourceHint,
        kind: "schedule",
        actions: ["Load"],
        targets: [`Characters/schedules/${npcId}`],
        loadTargets: [`characters/schedules/${npcId.toLowerCase()}`],
        summary: "定义角色初始行动日程",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: sourceHint,
        kind: "gift_tastes",
        actions: ["EditData"],
        targets: ["Data/NPCGiftTastes"],
        summary: "定义角色礼物喜好",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: sourceHint,
        kind: "events",
        actions: ["EditData"],
        targets: ["Data/Events/Town", "Data/Events/FarmHouse"],
        summary: "事件脚本提及（粗略）：Town、FarmHouse",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
    );
  }

  // Sophia：故意构造多个立绘包 + Load 冲突（SVE 本体 Load + SVE Seasonal Portraits 也 Load Portraits/Sophia，外加 Portraiture 高清包）
  if (npcId === "Sophia") {
    rules.push(
      {
        suiteMatcher: "10612",
        kind: "portrait",
        actions: ["Load"],
        targets: ["Portraits/Sophia", "Portraits/Sophia_Beach", "Portraits/Sophia_Winter"],
        loadTargets: ["portraits/sophia"],
        summary: "整图载入 (Load) 默认、海滩、冬季立绘",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "季节条件 · 配置项开关",
        variants: [
          { rel: "assets/Sophia_Spring.png", label: "Sophia · 春季", sheet: true },
          { rel: "assets/Sophia_Beach.png", label: "Sophia · 海滩", sheet: true },
          { rel: "assets/Sophia_Winter.png", label: "Sophia · 冬季", sheet: true },
        ],
      },
      {
        suiteMatcher: "999",
        kind: "portrait",
        actions: ["Portraiture"],
        targets: ["Portraits/Sophia_Spring", "Portraits/Sophia_Winter_Outdoor"],
        summary: "Portraiture 高清立绘（2 张贴图）",
        priority: "Portraiture",
        priorityRank: 1000,
        frameworkRank: 3,
        isConditional: false,
        conditionNote: "立绘包：Sophia HD",
        variants: [
          { rel: "Portraits/Sophia/Sophia_Spring.png", label: "Sophia · Portraiture HD", hd: true, sheet: true },
          { rel: "Portraits/Sophia/Sophia_Winter_Outdoor.png", label: "Sophia · 冬季户外 HD", hd: true, sheet: true },
        ],
      },
      {
        suiteMatcher: "9312",
        kind: "dialogue",
        actions: ["EditData"],
        targets: ["Characters/Dialogue/Sophia"],
        summary: "修改或扩展日常对话",
        priority: "High",
        priorityRank: 100,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "好感/关系条件 · 联动模组条件",
      },
    );
  }

  // 里村角色：挂载独立中文汉化与节庆扩展
  if (sourceHint === "7286") {
    rules.push(
      {
        suiteMatcher: "Yuki.RSVChinese",
        kind: "character_data",
        actions: ["EditData"],
        targets: ["Data/Characters"],
        summary: "修改角色数据：显示名",
        priority: "Late",
        priorityRank: 1000,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "Yuki.RSVChinese",
        kind: "dialogue",
        actions: ["EditData"],
        targets: [`Characters/Dialogue/${npcId}`],
        summary: "修改或扩展日常对话",
        priority: "Late",
        priorityRank: 1000,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "19834",
        kind: "events",
        actions: ["EditData"],
        targets: ["Data/Events/Custom_Ridgeside_RidgesideVillage"],
        summary: "事件脚本提及（粗略）：Custom_Ridgeside_RidgesideVillage",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "事件/节日条件",
      },
    );
  }

  // 原版热门可婚村民（Abigail / Haley / Sebastian / Leah / Shane / Penny / Emily / Alex / Sam / Elliott / Harvey / Maru）
  const mainMarriageable = [
    "Abigail",
    "Haley",
    "Sebastian",
    "Leah",
    "Shane",
    "Penny",
    "Emily",
    "Alex",
    "Sam",
    "Elliott",
    "Harvey",
    "Maru",
  ];
  if (mainMarriageable.includes(npcId)) {
    // 1. Seasonal Villager Outfits (启用，EditImage 四季换装 + 行走图)
    rules.push(
      {
        suiteMatcher: "5450",
        kind: "portrait",
        actions: ["EditImage"],
        targets: [`Portraits/${npcId}`, `Portraits/${npcId}_Beach`, `Portraits/${npcId}_Winter`],
        summary: "替换默认、海滩、冬季立绘",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "季节条件 · 天气条件 · 配置项开关",
        variants: [
          { rel: `assets/Portraits/${npcId}_Spring.png`, label: `${npcId} · 春季`, sheet: true },
          { rel: `assets/Portraits/${npcId}_Beach.png`, label: `${npcId} · 海滩`, sheet: true },
          { rel: `assets/Portraits/${npcId}_Winter.png`, label: `${npcId} · 冬季`, sheet: true },
        ],
      },
      {
        suiteMatcher: "5450",
        kind: "appearance",
        actions: ["EditImage"],
        targets: [`Characters/${npcId}`, `Characters/${npcId}_Beach`, `Characters/${npcId}_Winter`],
        summary: "替换默认、海滩、冬季行走图外观",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "季节条件 · 地点/室内外条件",
        variants: [{ rel: `assets/Characters/${npcId}_Spring.png`, label: `${npcId} 四季行走图`, sheet: false }],
      },
      // 2. Diverse Stardew Valley (DSV)（启用，High 优先级高清立绘，在 CP 层胜出）
      {
        suiteMatcher: "8762",
        kind: "portrait",
        actions: ["EditImage"],
        targets: [`Portraits/${npcId}`, `Portraits/${npcId}_Winter`],
        summary: "替换默认、冬季立绘",
        priority: "High",
        priorityRank: 100,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "配置项开关 · 季节条件",
        variants: [
          { rel: `assets/Portraits/${npcId}_DSV.png`, label: `${npcId} · DSV`, hd: true, sheet: true },
          { rel: `assets/Portraits/${npcId}_DSV_Winter.png`, label: `${npcId} · DSV 冬季`, hd: true, sheet: true },
        ],
      },
      // 3. Seasonal Cute Characters (SCC)（默认已停用，供前端切换“显示已停用模组”验证）
      {
        suiteMatcher: "5307",
        kind: "portrait",
        actions: ["EditImage"],
        targets: [`Portraits/${npcId}`, `Portraits/${npcId}_Beach`],
        summary: "替换默认、海滩立绘",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "季节条件",
        variants: [{ rel: `assets/Portraits/${npcId}_SCC.png`, label: `${npcId} · SCC`, sheet: true }],
      },
      // 4. Nyapu's Portraits（默认已停用）
      {
        suiteMatcher: "8467",
        kind: "portrait",
        actions: ["EditImage"],
        targets: [`Portraits/${npcId}`],
        summary: "替换默认立绘",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
        variants: [{ rel: `assets/${npcId}.png`, label: `${npcId} · Nyapu`, sheet: true }],
      },
      // 5. SVE 对原版可婚角色扩展礼物喜好、对话与事件
      {
        suiteMatcher: "3753",
        kind: "dialogue",
        actions: ["EditData"],
        targets: [`Characters/Dialogue/${npcId}`, `Characters/Dialogue/MarriageDialogue${npcId}`],
        summary: "修改日常与婚后对话",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "3753",
        kind: "gift_tastes",
        actions: ["EditData"],
        targets: ["Data/NPCGiftTastes"],
        summary: "修改礼物喜好条目",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "3753",
        kind: "events",
        actions: ["EditData"],
        targets: ["Data/Events/Town", "Data/Events/SeedShop", "Data/Events/Saloon"],
        summary: "事件脚本提及（粗略）：Town、SeedShop、Saloon",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
    );
  }

  // Abigail 专属：故意构造日程 Load 冲突（SVE 与多角恋甜蜜同时 Load Characters/schedules/Abigail）+ Portraiture 高清立绘
  if (npcId === "Abigail") {
    rules.push(
      {
        suiteMatcher: "999",
        kind: "portrait",
        actions: ["Portraiture"],
        targets: ["Portraits/Abigail"],
        summary: "Portraiture 高清立绘（1 张贴图）",
        priority: "Portraiture",
        priorityRank: 1000,
        frameworkRank: 3,
        isConditional: false,
        conditionNote: "立绘包：Anime HD",
        variants: [{ rel: "Portraits/AnimeHD/Abigail.png", label: "Abigail · Portraiture HD", hd: true, sheet: true }],
      },
      {
        suiteMatcher: "3753",
        kind: "schedule",
        actions: ["Load"],
        targets: ["Characters/schedules/Abigail"],
        loadTargets: ["characters/schedules/abigail"],
        summary: "修改每日行动日程",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "20750",
        kind: "schedule",
        actions: ["Load"],
        targets: ["Characters/schedules/Abigail"],
        loadTargets: ["characters/schedules/abigail"],
        summary: "修改每日行动日程",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: true,
        conditionNote: "好感/关系条件",
      },
      {
        suiteMatcher: "20750",
        kind: "character_data",
        actions: ["EditData"],
        targets: ["Data/Characters"],
        summary: "修改角色数据：可结婚设定、婚后房间/庭院",
        priority: "High",
        priorityRank: 100,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
    );
  }

  // Gunther / Marlon / Morris / Wizard：SVE 对原版配角的深度改造
  if (["Gunther", "Marlon", "Morris", "Wizard", "Krobus", "Sandy", "Leo"].includes(npcId)) {
    rules.push(
      {
        suiteMatcher: "3753",
        kind: "character_data",
        actions: ["EditData"],
        targets: ["Data/Characters"],
        summary: "修改角色数据：社交送礼权限、住处位置、日历与社交栏显示",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "3753",
        kind: "dialogue",
        actions: ["EditData"],
        targets: [`Characters/Dialogue/${npcId}`],
        summary: "修改或扩展日常对话",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
      {
        suiteMatcher: "3753",
        kind: "gift_tastes",
        actions: ["EditData"],
        targets: ["Data/NPCGiftTastes"],
        summary: "修改礼物喜好条目",
        priority: "Default",
        priorityRank: 0,
        frameworkRank: 1,
        isConditional: false,
        conditionNote: null,
      },
    );
  }

  rules.push(...stressExtras(npcId));
  return rules;
}

function buildOneNpc(
  suites: ModSuite[],
  assetsSink: MockAssetSpecSink,
  seed: {
    id: string;
    name_en: string;
    name_zh: string | null;
    isVanilla: boolean;
    sourceHint: string | null;
    giftable: boolean;
    backstage?: NpcBackstageKind;
  },
): { card: NpcSummaryCard; groups: NpcEditCategoryGroup[] } {
  const sourceSuite = seed.sourceHint ? findSuiteByHint(suites, seed.sourceHint) : undefined;
  const sourceEnabled = seed.isVanilla ? true : (sourceSuite ? sourceSuite.enabled_state !== "disabled" : true);

  // 剧情角色只有立绘 / 行走图；幕后角色没有礼物喜好（与后端 backstage_kind 规则一致）
  const rawRules = rulesForNpc(seed.id, seed.isVanilla, seed.sourceHint).filter((r) =>
    seed.backstage === "story_actor" ? r.kind === "portrait" || r.kind === "appearance" : seed.backstage === "hidden_npc" ? r.kind !== "gift_tastes" : true,
  );
  const counts = emptyCounts();
  const disabledCounts = emptyCounts();
  const enabledSuites = new Set<string>();
  const disabledSuites = new Set<string>();
  let npcHasConflict = false;
  let modAvatar: NpcAvatarRef | null = null;
  const groups: NpcEditCategoryGroup[] = [];

  for (const meta of KIND_META) {
    const kindRules = rawRules
      .map((r, idx) => ({ r, idx, suite: findSuiteByHint(suites, r.suiteMatcher) }))
      .filter((x): x is { r: RawRule; idx: number; suite: ModSuite } => !!x.suite && x.r.kind === meta.kind);
    if (kindRules.length === 0) continue;

    // 检测同一目标资源被多个已启用套件同时 Load 的冲突
    const loadMap = new Map<string, string[]>();
    for (const { r, suite } of kindRules) {
      if (suite.enabled_state === "disabled") continue;
      for (const lt of r.loadTargets ?? []) {
        const list = loadMap.get(lt) ?? [];
        if (!list.includes(suite.suite_key)) list.push(suite.suite_key);
        loadMap.set(lt, list);
      }
    }
    const conflictTargetsLower = new Set<string>(
      [...loadMap.entries()].filter(([, owners]) => owners.length > 1).map(([k]) => k),
    );

    // 推测立绘与外观类别下最终生效的启用模组
    let winnerKey: string | null = null;
    if (meta.kind === "portrait" || meta.kind === "appearance") {
      let bestScore: [number, number, number, number] | null = null;
      for (const { r, idx, suite } of kindRules) {
        if (suite.enabled_state === "disabled") continue;
        const phase = r.actions.includes("Load") ? 1 : 2;
        const score: [number, number, number, number] = [r.frameworkRank, phase, r.priorityRank, idx];
        if (
          !bestScore ||
          score[0] > bestScore[0] ||
          (score[0] === bestScore[0] && score[1] > bestScore[1]) ||
          (score[0] === bestScore[0] && score[1] === bestScore[1] && score[2] > bestScore[2]) ||
          (score[0] === bestScore[0] &&
            score[1] === bestScore[1] &&
            score[2] === bestScore[2] &&
            score[3] >= bestScore[3])
        ) {
          bestScore = score;
          winnerKey = suite.suite_key;
        }
      }
    }

    let groupConflict = false;
    let enabledCount = 0;
    let disabledCount = 0;

    const items: NpcModEditItem[] = kindRules.map(({ r, suite }) => {
      const enabled = suite.enabled_state !== "disabled";
      const conflictTargets = r.targets.filter((t) => conflictTargetsLower.has(t.toLowerCase()));
      const hasConflict = enabled && conflictTargets.length > 0;
      if (hasConflict) {
        groupConflict = true;
        npcHasConflict = true;
      }
      if (enabled) {
        enabledCount += 1;
        bumpCount(counts, meta.kind);
        enabledSuites.add(suite.suite_key);
      } else {
        disabledCount += 1;
        bumpCount(disabledCounts, meta.kind);
        disabledSuites.add(suite.suite_key);
      }

      const compRel = suite.components[0]?.rel_path ?? suite.display_name;
      const previewAssets: PreviewAssetItem[] = (r.variants ?? []).map((v) => {
        const assetId = `npc_mock::${suite.suite_key}::${v.rel}`;
        const width = v.hd ? 256 : v.sheet !== false ? 128 : 64;
        const height = v.hd ? 384 : v.sheet !== false ? 192 : 128;
        const pixel = !v.hd;
        assetsSink.set(assetId, {
          suite_key: suite.suite_key,
          kind: v.sheet !== false ? "portrait" : "ui_sprite",
          group: seed.id,
          subject: seed.id,
          variant: v.label,
          pixel,
        });
        return {
          asset_id: assetId,
          rel_path: `${compRel}/${v.rel}`,
          label: v.label,
          group: seed.id,
          width,
          height,
          is_portrait_sheet: v.sheet !== false,
          is_pixel_art: pixel,
          size_bytes: v.hd ? 184_320 : 28_640,
        };
      });

      return {
        suite_key: suite.suite_key,
        display_name: suite.display_name,
        category: suite.category,
        enabled,
        is_source_mod: sourceSuite?.suite_key === suite.suite_key,
        actions: [...r.actions],
        targets: [...r.targets],
        summary: r.summary,
        priority: r.priority,
        is_conditional: r.isConditional,
        condition_note: r.conditionNote,
        has_conflict: hasConflict,
        conflict_targets: conflictTargets,
        is_effective_winner: winnerKey === suite.suite_key,
        is_rough: meta.is_rough,
        preview_assets: previewAssets,
      };
    });

    items.sort((a, b) => {
      if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
      if (a.is_effective_winner !== b.is_effective_winner) return a.is_effective_winner ? -1 : 1;
      if (a.has_conflict !== b.has_conflict) return a.has_conflict ? -1 : 1;
      return a.display_name.localeCompare(b.display_name);
    });

    if (meta.kind === "portrait") {
      const activePortrait =
        items.find((i) => i.enabled && i.is_effective_winner && i.preview_assets.length > 0) ??
        items.find((i) => i.enabled && i.preview_assets.length > 0);
      if (activePortrait) {
        const asset = activePortrait.preview_assets[0];
        modAvatar = {
          source: "mod",
          suite_key: activePortrait.suite_key,
          suite_name: activePortrait.display_name,
          asset_id: asset.asset_id,
          data_url: null,
          width: asset.width,
          height: asset.height,
          is_portrait_sheet: asset.is_portrait_sheet,
          is_pixel_art: asset.is_pixel_art,
        };
      }
    }

    groups.push({
      kind: meta.kind,
      label_zh: meta.label_zh,
      is_rough: meta.is_rough,
      has_conflict: groupConflict,
      effective_suite_key: winnerKey,
      enabled_count: enabledCount,
      disabled_count: disabledCount,
      items,
    });
  }

  for (const k of enabledSuites) disabledSuites.delete(k);

  const avatar: NpcAvatarRef | null =
    modAvatar ??
    (seed.isVanilla
      ? {
          source: "vanilla",
          suite_key: null,
          suite_name: null,
          asset_id: null,
          data_url: portraitSheetSvg("vanilla_xnb", seed.id, true),
          width: 128,
          height: 192,
          is_portrait_sheet: true,
          is_pixel_art: true,
        }
      : null);

  const card: NpcSummaryCard = {
    id: seed.id,
    display_name: seed.name_zh ?? seed.name_en,
    name_en: seed.name_en,
    name_zh: seed.name_zh,
    source: seed.isVanilla ? "vanilla" : "mod",
    source_suite_key: sourceSuite?.suite_key ?? null,
    source_suite_name: sourceSuite?.display_name ?? null,
    source_enabled: sourceEnabled,
    can_receive_gifts: seed.giftable,
    avatar,
    counts,
    disabled_counts: disabledCounts,
    has_conflict: npcHasConflict,
    enabled_mod_count: enabledSuites.size,
    disabled_mod_count: disabledSuites.size,
    backstage_kind: seed.backstage ?? null,
  };

  return { card, groups };
}

function buildAllMockNpcs(suites: ModSuite[], assetsSink: MockAssetSpecSink) {
  const allSeeds = [
    ...VANILLA_SEEDS.map((v) => ({
      id: v.id,
      name_en: v.name_en,
      name_zh: v.name_zh,
      isVanilla: true,
      sourceHint: null,
      giftable: v.giftable,
    })),
    ...(npcStressEnabled() ? [...CUSTOM_SEEDS, ...stressSeeds().filter((c) => findSuiteByHint(suites, c.source_nexus_or_uid))] : CUSTOM_SEEDS).map((c) => ({
      id: c.id,
      name_en: c.name_en,
      name_zh: c.name_zh,
      isVanilla: false,
      sourceHint: c.source_nexus_or_uid,
      giftable: c.giftable,
      backstage: c.backstage,
    })),
  ];

  const built = allSeeds.map((s) => buildOneNpc(suites, assetsSink, s));
  built.sort((a, b) => {
    if (!!a.card.backstage_kind !== !!b.card.backstage_kind) return a.card.backstage_kind ? 1 : -1;
    if (a.card.source_enabled !== b.card.source_enabled) return a.card.source_enabled ? -1 : 1;
    if (a.card.has_conflict !== b.card.has_conflict) return a.card.has_conflict ? -1 : 1;
    if ((a.card.source === "vanilla") !== (b.card.source === "vanilla")) {
      return a.card.source === "vanilla" ? -1 : 1;
    }
    if (a.card.enabled_mod_count !== b.card.enabled_mod_count) {
      return b.card.enabled_mod_count - a.card.enabled_mod_count;
    }
    return a.card.id.localeCompare(b.card.id);
  });
  return built;
}

export function mockListNpcs(suites: ModSuite[], assetsSink: MockAssetSpecSink): NpcListResponse {
  const built = buildAllMockNpcs(suites, assetsSink);
  const items = built.map((b) => b.card);
  // 剧情 / 幕后角色不计入各项计数（与后端 list_npcs 一致）
  const shown = items.filter((c) => !c.backstage_kind);
  const vanillaCount = shown.filter((c) => c.source === "vanilla").length;
  const customActiveCount = shown.filter((c) => c.source === "mod" && c.source_enabled).length;
  const customDisabledCount = shown.filter((c) => c.source === "mod" && !c.source_enabled).length;
  const conflictCount = shown.filter((c) => c.source_enabled && c.has_conflict).length;

  return {
    items,
    total_active_npcs: vanillaCount + customActiveCount,
    vanilla_count: vanillaCount,
    custom_active_count: customActiveCount,
    custom_disabled_count: customDisabledCount,
    conflict_npc_count: conflictCount,
    backstage_count: items.length - shown.length,
    scan_ms: 148,
    from_cache: true,
  };
}

export function mockGetNpcDetail(
  suites: ModSuite[],
  assetsSink: MockAssetSpecSink,
  payload: NpcDetailRequest,
): NpcDetailResponse | null {
  const q = (payload.npc_id ?? "").trim().toLowerCase();
  if (!q) return null;
  const built = buildAllMockNpcs(suites, assetsSink);
  const hit = built.find((b) => b.card.id.toLowerCase() === q);
  if (!hit) return null;
  const isVanilla = hit.card.source === "vanilla";
  return {
    npc: hit.card,
    vanilla_portrait_data_url: isVanilla ? portraitSheetSvg("vanilla_xnb", hit.card.id, true) : null,
    vanilla_portrait_width: isVanilla ? 128 : 0,
    vanilla_portrait_height: isVanilla ? 192 : 0,
    vanilla_is_portrait_sheet: isVanilla,
    groups: hit.groups,
  };
}

// ─────────────────────── NPC 外观选择 Mock 数据（覆盖 Abigail / Jas / Alissa / Wizard / Sophia） ───────────────────────

export interface MockNpcLookState {
  installed: boolean;
  enabled: boolean;
  installedVersion: string | null;
  bundledVersion: string;
  looksGeneratedAt: string | null;
  /** hd：null / 缺省 = 跟随 Portraiture，"vanilla" = 不用高清，其余 = 高清文件夹名（契约 P.2） */
  choices: Map<string, { portrait: string | null; sprite: string | null; hd?: string | null }>;
  cleanedChoices: NpcLookCleanedChoice[];
}

interface MockLookOptionSeed {
  id: string;
  name: string;
  partial: boolean;
  notes: string[];
  variant_labels: string[];
  seedTag: string;
  pixel: boolean;
}

interface MockNpcLookSeed {
  npc_id: string;
  display_name: string;
  portraiture_managed: boolean;
  portrait_default: string;
  portrait_options: MockLookOptionSeed[];
  sprite_default: string;
  sprite_options: MockLookOptionSeed[];
}

const MOCK_NPC_LOOK_SEEDS: MockNpcLookSeed[] = [
  {
    npc_id: "Abigail",
    display_name: "阿比盖尔",
    portraiture_managed: false,
    portrait_default: "nexus:1839",
    portrait_options: [
      {
        id: "nexus:1839",
        name: "OhoDavi 二次元立绘",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "ohodavi_abigail",
        pixel: false,
      },
      {
        id: "nexus:21356",
        name: "Manch's Fisharia 二次元立绘（XNB）",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "fisharia_abigail",
        pixel: false,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "vanilla_abigail",
        pixel: true,
      },
    ],
    sprite_default: "nexus:30139",
    sprite_options: [
      {
        id: "nexus:30139",
        name: "Peach yogurt 行走图美化",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "peach_abigail_sprite",
        pixel: true,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "vanilla_abigail_sprite",
        pixel: true,
      },
    ],
  },
  {
    npc_id: "Haley",
    display_name: "海莉",
    portraiture_managed: false,
    portrait_default: "nexus:1839",
    portrait_options: [
      {
        id: "nexus:1839",
        name: "OhoDavi 二次元立绘",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "ohodavi_haley",
        pixel: false,
      },
      {
        id: "nexus:21356",
        name: "Manch's Fisharia 二次元立绘（XNB）",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "fisharia_haley",
        pixel: false,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "vanilla_haley",
        pixel: true,
      },
    ],
    sprite_default: "nexus:30139",
    sprite_options: [
      {
        id: "nexus:30139",
        name: "Peach yogurt 行走图美化",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "peach_haley_sprite",
        pixel: true,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "vanilla_haley_sprite",
        pixel: true,
      },
    ],
  },
  {
    npc_id: "Jas",
    display_name: "贾斯",
    portraiture_managed: false,
    portrait_default: "nexus:1839",
    portrait_options: [
      {
        id: "nexus:1839",
        name: "OhoDavi 二次元立绘",
        partial: false,
        notes: [],
        variant_labels: ["冬装", "默认"],
        seedTag: "ohodavi_jas",
        pixel: false,
      },
      {
        id: "nexus:21356",
        name: "Manch's Fisharia 二次元立绘",
        partial: false,
        notes: [],
        variant_labels: ["冬装", "默认"],
        seedTag: "fisharia_jas",
        pixel: false,
      },
      {
        id: "uid:Rizum.JasRedraw",
        name: "Rizum 贾斯重绘",
        partial: false,
        notes: [],
        variant_labels: ["冬装", "默认"],
        seedTag: "rizum_jas",
        pixel: true,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["冬装", "默认"],
        seedTag: "vanilla_jas",
        pixel: true,
      },
    ],
    sprite_default: "vanilla",
    sprite_options: [
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["冬装", "默认"],
        seedTag: "vanilla_jas_sprite",
        pixel: true,
      },
      {
        id: "uid:Rizum.JasRedraw",
        name: "Rizum 贾斯重绘",
        partial: true,
        notes: ["这一套只画了部分季节的衣服，其他时候也穿这一套的常服"],
        variant_labels: ["冬装", "默认"],
        seedTag: "rizum_jas_sprite",
        pixel: true,
      },
    ],
  },
  {
    npc_id: "Alissa",
    display_name: "艾莉莎",
    portraiture_managed: false,
    portrait_default: "nexus:21401",
    portrait_options: [
      {
        id: "nexus:21401",
        name: "RSV Seasonal Outfits（里村四季服饰）",
        partial: true,
        notes: ["节日装没法单独切换，节日那天会穿这一套的常服"],
        variant_labels: ["花舞节", "雨天装", "春装", "夏装", "秋装", "冬装", "默认"],
        seedTag: "rsv_seasonal_alissa",
        pixel: true,
      },
      {
        id: "nexus:7286",
        name: "Ridgeside Village（里村本体）",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "rsv_base_alissa",
        pixel: true,
      },
    ],
    sprite_default: "nexus:21401",
    sprite_options: [
      {
        id: "nexus:21401",
        name: "RSV Seasonal Outfits（里村四季服饰）",
        partial: true,
        notes: ["节日装没法单独切换，节日那天会穿这一套的常服"],
        variant_labels: ["花舞节", "雨天装", "春装", "夏装", "秋装", "冬装", "默认"],
        seedTag: "rsv_seasonal_alissa_sprite",
        pixel: true,
      },
      {
        id: "nexus:7286",
        name: "Ridgeside Village（里村本体）",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "rsv_base_alissa_sprite",
        pixel: true,
      },
    ],
  },
  {
    npc_id: "Wizard",
    display_name: "法师",
    portraiture_managed: false,
    portrait_default: "nexus:16893",
    portrait_options: [
      {
        id: "nexus:16893",
        name: "Romanceable Rasmodia - 女法师",
        partial: false,
        notes: [],
        variant_labels: ["花舞节", "海滩装", "默认"],
        seedTag: "rasmodia_wizard",
        pixel: true,
      },
      {
        id: "nexus:10612",
        name: "Seasonal Cute Characters SVE",
        partial: false,
        notes: [],
        variant_labels: ["花舞节", "春装", "夏装", "秋装", "冬装（室内）", "默认"],
        seedTag: "scc_sve_wizard",
        pixel: true,
      },
      {
        id: "nexus:3753",
        name: "Stardew Valley Expanded",
        partial: false,
        notes: [],
        variant_labels: ["默认"],
        seedTag: "sve_wizard",
        pixel: true,
      },
      {
        id: "nexus:1839",
        name: "OhoDavi 二次元立绘",
        partial: false,
        notes: [],
        variant_labels: ["默认"],
        seedTag: "ohodavi_wizard",
        pixel: false,
      },
      {
        id: "nexus:21356",
        name: "Manch's Fisharia 二次元立绘",
        partial: false,
        notes: [],
        variant_labels: ["默认"],
        seedTag: "fisharia_wizard",
        pixel: false,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["默认"],
        seedTag: "vanilla_wizard",
        pixel: true,
      },
    ],
    sprite_default: "nexus:16893",
    sprite_options: [
      {
        id: "nexus:16893",
        name: "Romanceable Rasmodia - 女法师",
        partial: true,
        notes: ["有些只改局部的小细节（比如饰品、发型）是叠加在别的美化上的，用这一套时不显示"],
        variant_labels: ["花舞节", "海滩装", "默认"],
        seedTag: "rasmodia_wizard_sprite",
        pixel: true,
      },
      {
        id: "nexus:10612",
        name: "Seasonal Cute Characters SVE",
        partial: false,
        notes: [],
        variant_labels: ["花舞节", "春装", "夏装", "秋装", "冬装（室内）", "默认"],
        seedTag: "scc_sve_wizard_sprite",
        pixel: true,
      },
      {
        id: "nexus:3753",
        name: "Stardew Valley Expanded",
        partial: false,
        notes: [],
        variant_labels: ["默认"],
        seedTag: "sve_wizard_sprite",
        pixel: true,
      },
      {
        id: "vanilla",
        name: "游戏原版",
        partial: false,
        notes: [],
        variant_labels: ["默认"],
        seedTag: "vanilla_wizard_sprite",
        pixel: true,
      },
    ],
  },
  {
    npc_id: "Sophia",
    display_name: "索菲娅",
    portraiture_managed: true,
    portrait_default: "nexus:10612",
    portrait_options: [
      {
        id: "nexus:10612",
        name: "Seasonal Cute Characters SVE",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "周末淡妆", "冬装（室内）", "冬装（室外）", "春装", "夏装", "秋装", "默认"],
        seedTag: "scc_sve_sophia",
        pixel: true,
      },
      {
        id: "nexus:3753",
        name: "Stardew Valley Expanded（本体）",
        partial: true,
        notes: ["有些只改局部的小细节（比如饰品、发型）是叠加在别的美化上的，用这一套时不显示"],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "sve_sophia",
        pixel: true,
      },
    ],
    sprite_default: "nexus:10612",
    sprite_options: [
      {
        id: "nexus:10612",
        name: "Seasonal Cute Characters SVE",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装（室内）", "冬装（室外）", "春装", "夏装", "秋装", "默认"],
        seedTag: "scc_sve_sophia_sprite",
        pixel: true,
      },
      {
        id: "nexus:3753",
        name: "Stardew Valley Expanded（本体）",
        partial: false,
        notes: [],
        variant_labels: ["海滩装", "冬装", "默认"],
        seedTag: "sve_sophia_sprite",
        pixel: true,
      },
    ],
  },
];

/** 所在模组已停用 / 删除的方案 id（由 mock-backend 在每次调用前按当前模组状态更新） */
let unavailableLookIds = new Set<string>();
export function setMockLookUnavailable(ids: Set<string>) {
  unavailableLookIds = ids;
}
/** 去掉已停用模组的方案后的种子（与后端重新生成 looks.json 一致）；一套都不剩的角色不出现 */
function liveSeed(seed: MockNpcLookSeed): MockNpcLookSeed | null {
  const keep = (o: MockLookOptionSeed) => !unavailableLookIds.has(o.id);
  const portrait_options = seed.portrait_options.filter(keep);
  const sprite_options = seed.sprite_options.filter(keep);
  if (portrait_options.length < 2 && sprite_options.length < 2) return null;
  return {
    ...seed,
    portrait_options,
    sprite_options,
    portrait_default: portrait_options.some((o) => o.id === seed.portrait_default) ? seed.portrait_default : (portrait_options[0]?.id ?? ""),
    sprite_default: sprite_options.some((o) => o.id === seed.sprite_default) ? seed.sprite_default : (sprite_options[0]?.id ?? ""),
  };
}
function liveSeeds(): MockNpcLookSeed[] {
  return MOCK_NPC_LOOK_SEEDS.map(liveSeed).filter((x): x is MockNpcLookSeed => !!x);
}


// ─────────────────────────── V1.5 P 节：Portraiture 高清立绘 ───────────────────────────

const PORTRAITURE_KEY = "nexus:999";

interface MockHdSeed {
  id: string;
  name: string;
  source_kind: "direct_folder" | "content_pack" | "hdp_aggregate" | "hdp_sideload";
  source_unique_id: string | null;
  /** 关联套件（内容包 = 所属套件；直放文件夹 = Portraiture 本体） */
  suite_key: string | null;
  variant_labels: string[];
  requires_portraiture_plus: boolean;
  /** 原图宽度（单格 = max(width / 2, 64)） */
  width: number;
  seedTag: string;
}

const hd = (x: Partial<MockHdSeed> & Pick<MockHdSeed, "id" | "name" | "source_kind">): MockHdSeed => ({
  source_unique_id: null,
  suite_key: PORTRAITURE_KEY,
  variant_labels: ["常服"],
  requires_portraiture_plus: false,
  width: 512,
  seedTag: `hd_${x.id}`,
  ...x,
});

/** 各角色的高清文件夹（契约 P.1：直放文件夹 → 内容包 → HDP 聚合 → 侧载） */
const MOCK_HD_SEEDS: Record<string, MockHdSeed[]> = {
  Abigail: [
    hd({ id: "OhoDavi.PortraitureHD", name: "OhoDavi 高清立绘", source_kind: "content_pack", source_unique_id: "OhoDavi.PortraitureHD", suite_key: "nexus:1839", variant_labels: ["常服", "海滩", "冬"] }),
    hd({ id: "HDP", name: "HD Portraits 整合 (HDP)", source_kind: "hdp_aggregate", suite_key: null, width: 256 }),
  ],
  Haley: [
    hd({ id: "SeasonalHD", name: "SeasonalHD", source_kind: "direct_folder", variant_labels: ["常服", "春", "冬（室内·妆容）", "花舞节"], requires_portraiture_plus: true }),
    hd({ id: "OhoDavi.PortraitureHD", name: "OhoDavi 高清立绘", source_kind: "content_pack", source_unique_id: "OhoDavi.PortraitureHD", suite_key: "nexus:1839", variant_labels: ["常服", "海滩"] }),
  ],
  Sophia: [
    hd({ id: "Sophia", name: "Sophia", source_kind: "direct_folder", variant_labels: ["常服", "春", "冬"] }),
    hd({ id: "LemurKat.SophiaHD", name: "Sophia 高清立绘包", source_kind: "content_pack", source_unique_id: "LemurKat.SophiaHD", suite_key: "nexus:10612", variant_labels: ["常服"], width: 256 }),
  ],
};

const MOCK_HD_WARNINGS: Record<string, NpcLookHdWarning[]> = {
  Sophia: [
    { rel_path: "Portraiture/Portraits/Sophia/Sophia_Summer.PNG", reason: "扩展名是大写的 .PNG，Portraiture 读不到这张图" },
    { rel_path: "[CP] Sophia HD/Portraits/extra/Sophia.png", reason: "内容包里的图片放在子文件夹里，Portraiture 进存档时会在这里中断加载" },
  ],
};

let portraitureState = { installed: true, enabled: true, plusEnabled: false, activeFolder: "HDP" as string | null };

function liveHdSeeds(npcId: string): MockHdSeed[] {
  if (!portraitureState.installed || !portraitureState.enabled) return [];
  const list = [...(MOCK_HD_SEEDS[npcId] ?? [])];
  for (const [folder, npcs] of extraHdFolders) if (npcs.includes(npcId)) list.unshift(hd({ id: folder, name: folder, source_kind: "direct_folder" }));
  if (stressEnabled() && npcId === "Sophia")
    list.push(hd({ id: `${NO_SPACE}.HD`, name: `${LONG_ZH}·${NO_SPACE}`, source_kind: "hdp_sideload", source_unique_id: `${NO_SPACE}.HD`, suite_key: null, variant_labels: ["常服", "春", "夏", "秋", "冬", "海滩", "花舞节"], requires_portraiture_plus: true }));
  return list.filter((x) => !(x.suite_key && x.suite_key !== PORTRAITURE_KEY && unavailableLookIds.has(x.suite_key)));
}

function hdNotes(x: MockHdSeed): string[] {
  return x.requires_portraiture_plus && !portraitureState.plusEnabled
    ? ["这一套里有按季节、室内外或节日切换的图，要装并启用 PortraiturePlus 才会自动换；没装时只显示常服。"]
    : [];
}

function hdOptionsFor(npcId: string, selected: string | null): NpcLookHdOptionView[] {
  const live = liveHdSeeds(npcId);
  if (live.length === 0) return [];
  const vanilla: NpcLookHdOptionView = {
    id: "vanilla", folder: "Vanilla", name: "不用高清（显示普通立绘）", source_kind: "vanilla", source_unique_id: null, suite_key: null,
    is_selected: selected === "vanilla", requires_portraiture_plus: false, notes: [], variant_count: 0, variant_labels: [], tile_size: null, preview: null,
  };
  return [
    vanilla,
    ...live.map((x) => ({
      id: x.id, folder: x.id, name: x.name, source_kind: x.source_kind, source_unique_id: x.source_unique_id, suite_key: x.suite_key,
      is_selected: selected === x.id, requires_portraiture_plus: x.requires_portraiture_plus, notes: hdNotes(x),
      variant_count: x.variant_labels.length, variant_labels: [...x.variant_labels], tile_size: Math.max(x.width / 2, 64),
      preview: {
        source: "mod", suite_key: x.suite_key, suite_name: x.name, asset_id: null, data_url: portraitSheetSvg(x.seedTag, npcId, false),
        width: x.width, height: x.width * 1.5, is_portrait_sheet: true, is_pixel_art: false,
      },
    })),
  ];
}

/** 暂存区装好 Portraiture 立绘包后：这些角色多一个直放文件夹（与后端装完重建 looks.json 一致） */
const extraHdFolders = new Map<string, string[]>();
export function mockAddHdFolder(folder: string, npcs: string[]) {
  extraHdFolders.set(folder, npcs);
}
export function mockRemoveHdFolder(folder: string) {
  extraHdFolders.delete(folder);
}

/** 由 mock-backend 在启停模组后同步：Portraiture / PortraiturePlus 是否装着、启用着 */
export function setMockPortraitureState(p: Partial<typeof portraitureState>) {
  portraitureState = { ...portraitureState, ...p };
}
export function mockHdOptionIds(npcId: string): string[] {
  const live = liveHdSeeds(npcId);
  return live.length ? ["vanilla", ...live.map((x) => x.id)] : [];
}
export function mockHdSuiteFolders(npcId: string, suiteKey: string): string[] {
  return liveHdSeeds(npcId)
    .filter((x) => x.suite_key === suiteKey)
    .map((x) => x.id);
}
export function mockNormalizeHdId(raw: string | null | undefined): string | null {
  const t = raw?.trim();
  if (!t) return null;
  return t.toLowerCase() === "vanilla" ? "vanilla" : t;
}
/** V1.6：与 Rust compute_linked_set_hd 及游戏内 F6（LookCycleHelper.CycleLinkedSet）完全一致的整套换高清联动计算 */
export function mockComputeLinkedSetHd(
  npcId: string,
  targetSetId: string | null,
  hasPortrait: boolean,
  currentHd: string | null | undefined,
): { nextHd: string | null; appliedHd: boolean; hdAutoDisabled: boolean; previousHdId: string | null } {
  const previousHdId = mockNormalizeHdId(currentHd);
  const live = liveHdSeeds(npcId);
  if (live.length === 0) {
    return { nextHd: previousHdId, appliedHd: false, hdAutoDisabled: false, previousHdId };
  }
  if (targetSetId === null) {
    return { nextHd: null, appliedHd: previousHdId !== null, hdAutoDisabled: false, previousHdId };
  }
  const sameSuite = live.filter((x) => x.suite_key === targetSetId);
  if (sameSuite.length === 1) {
    return { nextHd: sameSuite[0].id, appliedHd: true, hdAutoDisabled: false, previousHdId };
  }
  if (hasPortrait) {
    return { nextHd: "vanilla", appliedHd: true, hdAutoDisabled: previousHdId !== "vanilla", previousHdId };
  }
  return { nextHd: null, appliedHd: previousHdId !== null, hdAutoDisabled: false, previousHdId };
}
export function mockHdOptionName(npcId: string, id: string): string {
  return id === "vanilla" ? "不用高清（显示普通立绘）" : (liveHdSeeds(npcId).find((x) => x.id === id)?.name ?? id);
}
/** 有高清文件夹且 Portraiture 启用 = 对话立绘由 Portraiture 接管（契约 P.1） */
export function mockPortraitureManaged(npcId: string): boolean {
  return liveHdSeeds(npcId).length > 0;
}
function mockHdFolders(): NpcLookHdFolderSummary[] {
  const m = new Map<string, NpcLookHdFolderSummary>();
  for (const seed of liveSeeds())
    for (const x of liveHdSeeds(seed.npc_id)) {
      const cur = m.get(x.id);
      if (cur) cur.npc_count += 1;
      else m.set(x.id, { id: x.id, folder: x.id, name: x.name, source_kind: x.source_kind, source_unique_id: x.source_unique_id, suite_key: x.suite_key, npc_count: 1 });
    }
  return [...m.values()];
}
const isCustom = (c: { portrait: string | null; sprite: string | null; hd?: string | null }) => c.portrait !== null || c.sprite !== null || (c.hd ?? null) !== null;
export const mockLookChoiceIsDefault = (c: { portrait: string | null; sprite: string | null; hd?: string | null }) => !isCustom(c);

/** 清理失效选择（与后端 clean_choices_file 一致），返回清掉的条目 */
export function mockCleanLookChoices(look: MockNpcLookState): NpcLookCleanedChoice[] {
  const out: NpcLookCleanedChoice[] = [];
  for (const [npcId, ch] of [...look.choices.entries()]) {
    const raw = MOCK_NPC_LOOK_SEEDS.find((x) => x.npc_id === npcId);
    const seed = raw ? liveSeed(raw) : null;
    const name = raw?.display_name ?? npcId;
    if (ch.portrait && !seed?.portrait_options.some((o) => o.id === ch.portrait)) {
      out.push({ npc_id: npcId, display_name: name, kind: "portrait", removed_option_id: ch.portrait, reason: "所选立绘模组已停用、卸载或配置关闭，已回退默认" });
      ch.portrait = null;
    }
    if (ch.sprite && !seed?.sprite_options.some((o) => o.id === ch.sprite)) {
      out.push({ npc_id: npcId, display_name: name, kind: "sprite", removed_option_id: ch.sprite, reason: "所选行走图模组已停用、卸载或配置关闭，已回退默认" });
      ch.sprite = null;
    }
    // V1.5 P.2：选的高清文件夹没了，或 Portraiture 停用 / 卸载 → 回到跟随 Portraiture
    if (ch.hd && ch.hd !== "vanilla" && !mockHdOptionIds(npcId).includes(ch.hd)) {
      out.push({ npc_id: npcId, display_name: name, kind: "hd", removed_option_id: ch.hd, reason: "所选高清立绘所在的模组或 Portraiture 已停用、卸载，已回到跟随 Portraiture" });
      ch.hd = null;
    }
    if (ch.hd === "vanilla" && mockHdOptionIds(npcId).length === 0) ch.hd = null;
    if (!isCustom(ch)) look.choices.delete(npcId);
  }
  return out;
}

/** 「全员换成…」：与后端 apply_npc_look_set_to_all 一致 */
export function mockApplyLookSetToAll(look: MockNpcLookState, setId: string, kind: "both" | "portrait" | "sprite" | "hd") {
  let setName: string | null = null;
  const applied: string[] = [];
  let changed = 0;
  let skipped = 0;
  let hdAutoDisabledCount = 0;
  for (const seed of liveSeeds()) {
    if (kind === "hd") {
      // V1.5 P.3：「vanilla」= 所有有高清选项的角色都改成不用高清；文件夹名 = 含这个文件夹的角色都换成它
      const ids = mockHdOptionIds(seed.npc_id);
      if (!ids.includes(setId)) {
        skipped++;
        continue;
      }
      setName ??= mockHdOptionName(seed.npc_id, setId);
      const before = look.choices.get(seed.npc_id) ?? { portrait: null, sprite: null, hd: null };
      if ((before.hd ?? null) !== setId) changed++;
      look.choices.set(seed.npc_id, { ...before, hd: setId });
      applied.push(seed.npc_id);
      continue;
    }
    const p = seed.portrait_options.find((o) => o.id === setId);
    const sp = seed.sprite_options.find((o) => o.id === setId);
    const wantP = kind !== "sprite" && !!p;
    const wantS = kind !== "portrait" && !!sp;
    if (!wantP && !wantS) {
      skipped++;
      continue;
    }
    setName ??= (p ?? sp)!.name;
    const before = look.choices.get(seed.npc_id) ?? { portrait: null, sprite: null, hd: null };
    const after = { ...before };
    if (kind === "portrait") after.portrait = setId;
    else if (kind === "sprite") after.sprite = setId;
    else {
      after.portrait = wantP ? setId : null;
      after.sprite = wantS ? setId : null;
      // V1.6：与单个 NPC 整套换及游戏内 F6（LookCycleHelper）完全一致
      const hdDecision = mockComputeLinkedSetHd(seed.npc_id, setId, wantP, before.hd);
      after.hd = hdDecision.nextHd;
      if (hdDecision.hdAutoDisabled) hdAutoDisabledCount++;
    }
    if (after.portrait !== before.portrait || after.sprite !== before.sprite || (after.hd ?? null) !== (before.hd ?? null)) changed++;
    if (!isCustom(after)) look.choices.delete(seed.npc_id);
    else look.choices.set(seed.npc_id, after);
    applied.push(seed.npc_id);
  }
  return { setName, applied, changed, skipped, hdAutoDisabledCount };
}

function mockSetsForSeed(seed: MockNpcLookSeed): NpcLookSetSummary[] {
  const map = new Map<string, NpcLookSetSummary>();
  for (const o of seed.portrait_options) {
    map.set(o.id, { id: o.id, name: o.name, has_portrait: true, has_sprite: false });
  }
  for (const o of seed.sprite_options) {
    const existing = map.get(o.id);
    if (existing) existing.has_sprite = true;
    else map.set(o.id, { id: o.id, name: o.name, has_portrait: false, has_sprite: true });
  }
  return [...map.values()].sort((a, b) => {
    const aVan = a.id === "vanilla" ? 1 : 0;
    const bVan = b.id === "vanilla" ? 1 : 0;
    if (aVan !== bVan) return aVan - bVan;
    const aBoth = a.has_portrait && a.has_sprite ? 0 : 1;
    const bBoth = b.has_portrait && b.has_sprite ? 0 : 1;
    if (aBoth !== bBoth) return aBoth - bBoth;
    return a.name.localeCompare(b.name);
  });
}

export function findMockNpcLookSeed(npcId: string): MockNpcLookSeed | undefined {
  const q = npcId.trim().toLowerCase();
  return liveSeeds().find((s) => s.npc_id.toLowerCase() === q);
}

export function mockGetNpcLookStatus(look: MockNpcLookState): NpcLookStatus {
  const customized = [...look.choices.values()].filter(isCustom).length;
  return {
    installed: look.installed,
    enabled: look.enabled,
    installed_version: look.installed ? look.installedVersion : null,
    bundled_version: look.bundledVersion,
    update_available: look.installed && !!look.installedVersion && look.installedVersion !== look.bundledVersion,
    rel_path: look.installed ? (look.enabled ? "SdvModManager.NpcLook" : ".SdvModManager.NpcLook") : null,
    looks_generated_at: look.installed ? look.looksGeneratedAt : null,
    looks_exists: look.installed && look.looksGeneratedAt !== null,
    switchable_npc_count: liveSeeds().length,
    customized_npc_count: look.installed ? customized : 0,
    cleaned_choices: [...look.cleanedChoices],
  };
}

export function mockGetNpcLookSummary(look: MockNpcLookState): NpcLookSummaryResponse {
  const status = mockGetNpcLookStatus(look);
  let portraitSwitchable = 0;
  let spriteSwitchable = 0;
  let customized = 0;
  let hdSwitchable = 0;
  const items: NpcLookNpcSummary[] = liveSeeds().map((seed) => {
    const ch = look.choices.get(seed.npc_id) ?? { portrait: null, sprite: null, hd: null };
    if (seed.portrait_options.length >= 2) portraitSwitchable += 1;
    if (seed.sprite_options.length >= 2) spriteSwitchable += 1;
    const hdCount = liveHdSeeds(seed.npc_id).length;
    if (hdCount > 0) hdSwitchable += 1;
    const hasCustom = isCustom(ch);
    if (hasCustom) customized += 1;
    return {
      npc_id: seed.npc_id,
      display_name: seed.display_name,
      portraiture_managed: hdCount > 0,
      portrait_option_count: seed.portrait_options.length,
      sprite_option_count: seed.sprite_options.length,
      hd_option_count: hdCount,
      portrait_default_option_id: seed.portrait_default,
      sprite_default_option_id: seed.sprite_default,
      selected_portrait_id: ch.portrait,
      selected_sprite_id: ch.sprite,
      selected_hd_id: ch.hd ?? null,
      has_custom_choice: hasCustom,
      has_partial_option:
        seed.portrait_options.some((o) => o.partial) || seed.sprite_options.some((o) => o.partial),
      sets: mockSetsForSeed(seed),
    };
  });
  return {
    status,
    switchable_npc_count: items.length,
    portrait_switchable_count: portraitSwitchable,
    sprite_switchable_count: spriteSwitchable,
    hd_switchable_count: hdSwitchable,
    customized_npc_count: customized,
    portraiture_installed: portraitureState.installed,
    portraiture_enabled: portraitureState.installed && portraitureState.enabled,
    portraiture_plus_enabled: portraitureState.plusEnabled,
    portraiture_active_folder: portraitureState.installed ? portraitureState.activeFolder : null,
    hd_folders: mockHdFolders(),
    items,
  };
}

export function mockGetNpcLookCandidates(
  look: MockNpcLookState,
  npcId: string,
): NpcLookCandidatesResponse | null {
  const seed = findMockNpcLookSeed(npcId);
  if (!seed) return null;
  const ch = look.choices.get(seed.npc_id) ?? { portrait: null, sprite: null, hd: null };

  const mapOptions = (
    opts: MockLookOptionSeed[],
    defaultId: string,
    selectedId: string | null,
    isPortrait: boolean,
  ): NpcLookOptionView[] => {
    const effective = selectedId ?? defaultId;
    return opts.map((o) => ({
      id: o.id,
      name: o.name,
      is_default: o.id === defaultId,
      is_selected: o.id === effective,
      partial: o.partial,
      notes: [...o.notes],
      variant_count: o.variant_labels.length,
      variant_labels: [...o.variant_labels],
      preview: {
        source: o.id === "vanilla" ? "vanilla" : "mod",
        suite_key: o.id === "vanilla" ? null : o.id,
        suite_name: o.name,
        asset_id: null,
        data_url: portraitSheetSvg(o.seedTag, seed.npc_id, o.pixel),
        width: isPortrait ? 128 : 64,
        height: isPortrait ? 192 : 128,
        is_portrait_sheet: isPortrait,
        is_pixel_art: o.pixel,
      },
    }));
  };

  return {
    npc_id: seed.npc_id,
    display_name: seed.display_name,
    portraiture_managed: mockPortraitureManaged(seed.npc_id),
    mod_installed: look.installed,
    mod_enabled: look.enabled,
    portraiture_installed: portraitureState.installed,
    portraiture_enabled: portraitureState.installed && portraitureState.enabled,
    portraiture_plus_enabled: portraitureState.plusEnabled,
    portraiture_active_folder: portraitureState.installed ? portraitureState.activeFolder : null,
    portrait: {
      default_option_id: seed.portrait_default,
      selected_option_id: ch.portrait,
      options: mapOptions(seed.portrait_options, seed.portrait_default, ch.portrait, true),
    },
    sprite: {
      default_option_id: seed.sprite_default,
      selected_option_id: ch.sprite,
      options: mapOptions(seed.sprite_options, seed.sprite_default, ch.sprite, false),
    },
    hd: {
      selected_option_id: ch.hd ?? null,
      options: hdOptionsFor(seed.npc_id, ch.hd ?? null),
      warnings: mockHdOptionIds(seed.npc_id).length ? [...(MOCK_HD_WARNINGS[seed.npc_id] ?? [])] : [],
    },
    sets: mockSetsForSeed(seed),
  };
}
