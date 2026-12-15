// 浏览器预览 Mock 后端 · V1.3 诊断扩展：SMAPI 官方兼容状态、缺前置解析、日志医生规则库、日志分享。
// 与 src-tauri/src/compat.rs / prereq.rs / smapi_log.rs 的输出结构一致，只用于开发预览和 e2e。
import type {
  CompatLink,
  CompatStatus,
  DependencyGraphResponse,
  MissingDepItem,
  MissingDepsResponse,
  ModSuite,
  SmapiCompat,
  SmapiLogIssue,
} from "./ipc-types";
import { LONG_AUTHOR, NO_SPACE, stressEnabled } from "./mock-stress";

const STATUSES: CompatStatus[] = ["ok", "optional", "workaround", "unofficial", "broken", "abandoned", "obsolete", "unknown"];

export function normalizeCompat(raw: string | null | undefined): CompatStatus {
  const s = (raw ?? "").trim().toLowerCase() as CompatStatus;
  return STATUSES.includes(s) ? s : "unknown";
}

export const isCompatProblem = (s: CompatStatus) => s === "broken" || s === "obsolete" || s === "abandoned";

interface CompatSeed {
  status: CompatStatus;
  summary: string;
  broke_in?: string;
  unofficial?: { version: string; url: string };
}

/** 按显示名挂到 mock 套件上的兼容列表记录（句式取自 smapi.io 真实返回） */
const COMPAT_SEED: Record<string, CompatSeed> = {
  "Better Junimos": {
    status: "unofficial",
    summary: "broken, use [unofficial version](https://github.com/hawkfalcon/Stardew-Mods/releases) (<small>2.1.5-unofficial.1-pathoschild</small>).",
    broke_in: "Stardew Valley 1.6",
    unofficial: { version: "2.1.5-unofficial.1-pathoschild", url: "https://smapi.io/mods#better-junimos" },
  },
  "Dynamic Game Assets 物品包": { status: "broken", summary: "broken, not updated yet.", broke_in: "Stardew Valley 1.6" },
  "Shop Tile Framework": { status: "abandoned", summary: "⚠ use [Shop Tile Framework Revived](#) or [Calcifer](https://www.nexusmods.com/stardewvalley/mods/28012) instead.", broke_in: "Stardew Valley 1.6" },
  "Juliet and Jessie the Joja Joke": { status: "workaround", summary: "⚠ use [Joja Joke Redux](https://www.nexusmods.com/stardewvalley/mods/99999) instead.", broke_in: "Stardew Valley 1.6" },
  "Gift Taste Helper": { status: "obsolete", summary: "✖ remove this mod (equivalent feature added in Stardew Valley 1.6)." },
  Portraiture: { status: "optional", summary: "use optional download." },
  "Destroyable Bushes": {
    status: "unofficial",
    summary: "⚠ use [unofficial update](https://community.playstarbound.com/threads/destroyable-bushes.1/) or [Bush Bloom Mod](https://www.nexusmods.com/stardewvalley/mods/15792) instead.",
    unofficial: { version: "1.5.3-unofficial.1-pathoschild", url: "https://smapi.io/mods#destroyable-bushes" },
  },
};

/** 预置的兼容说明中文译文（模拟 translate_compat_summaries 的缓存） */
const COMPAT_ZH: Record<string, string> = {
  "use Joja Joke Redux instead.": "请改用 Joja Joke Redux。",
  "remove this mod (equivalent feature added in Stardew Valley 1.6).": "删除此模组（星露谷 1.6 已加入同样的功能）。",
  "use unofficial update or Bush Bloom Mod instead.": "请改用非官方更新版或 Bush Bloom Mod。",
};
const compatZhCache = new Map<string, string>();

function slug(name: string): string {
  return name.trim().toLowerCase().replace(/[^\p{L}\p{N}.]+/gu, "-").replace(/^-+|-+$/g, "");
}

export function plainSummary(summary: string): string {
  return summary
    .trim()
    .replace(/^[⚠✖↻✓️\s]+/u, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<\/?[a-zA-Z][^>]*>/g, "")
    .replace(/\*\*/g, "")
    .trim();
}

export function compatLinks(summary: string, status: CompatStatus): CompatLink[] {
  const out: CompatLink[] = [];
  const text = summary.toLowerCase();
  const suggestsOther = ["instead", "consider using", "replaced by", "alternative", "use "].some((k) => text.includes(k));
  for (const m of summary.matchAll(/\[([^\]]+)\]\(([^)\s]*)\)/g)) {
    const label = plainSummary(m[1]);
    const raw = m[2].trim();
    const url = !raw || raw === "#" ? `https://smapi.io/mods#${slug(label)}` : raw.startsWith("#") ? `https://smapi.io/mods${raw}` : /^https?:\/\//.test(raw) ? raw : null;
    if (!url || out.some((l) => l.url === url)) continue;
    const lower = label.toLowerCase();
    out.push({ label, url, kind: lower.includes("unofficial") ? "unofficial" : suggestsOther ? "alternative" : "page" });
  }
  const stripped = summary.replace(/\[([^\]]+)\]\(([^)\s]*)\)/g, "");
  for (const m of stripped.matchAll(/https?:\/\/[^\s)<>"']+/g)) {
    const url = m[0].replace(/[.,;]+$/, "");
    if (!out.some((l) => l.url === url)) out.push({ label: url, url, kind: status === "unofficial" ? "unofficial" : "page" });
  }
  return out;
}

export function compatExplain(status: CompatStatus, links: CompatLink[], brokeIn: string | null): string {
  const since = brokeIn ? `（从 ${brokeIn.replace("Stardew Valley", "星露谷").trim()} 开始）` : "";
  let s =
    status === "ok"
      ? "兼容：最新版可以正常使用。"
      : status === "optional"
        ? "能用：要下载作者页面上的「可选文件」版本才兼容。"
        : status === "workaround"
          ? `有问题${since}：直接用会出错，需要按说明处理或换用别的模组。`
          : status === "unofficial"
            ? `原版已不能用${since}：作者没更新，但有网友做的非官方修复版，可以先用它。`
            : status === "broken"
              ? `已损坏${since}：游戏更新后不能用了，作者还没修。`
              : status === "abandoned"
                ? `已停更${since}：作者不再维护，以后也不太会修好，建议删掉或换用别的模组。`
                : status === "obsolete"
                  ? "已过时：游戏或别的模组已经自带这个功能了，建议删掉。"
                  : "官方兼容列表里没有它的记录，没法判断能不能用。";
  const alternatives = links.filter((l) => l.kind === "alternative").map((l) => l.label);
  if (alternatives.length) s += `可以换用：${alternatives.join("、")}。`;
  if (status !== "unofficial" && links.some((l) => l.kind === "unofficial")) s += "也有非官方修复版可用。";
  return s;
}

function cmpVer(a: string, b: string): number {
  const pa = a.split(/[.-]/).map((x) => parseInt(x, 10) || 0);
  const pb = b.split(/[.-]/).map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) if ((pa[i] ?? 0) !== (pb[i] ?? 0)) return (pa[i] ?? 0) - (pb[i] ?? 0);
  return 0;
}

export function compatFor(s: ModSuite): SmapiCompat {
  const seed =
    COMPAT_SEED[s.display_name] ??
    (stressEnabled() && s.display_name.includes(NO_SPACE)
      ? {
          status: "workaround" as const,
          summary: `⚠ use [${NO_SPACE} Continued Edition With A Very Long Name](#) or [${LONG_AUTHOR} Alternative](https://www.nexusmods.com/stardewvalley/mods/123456) instead.`,
          broke_in: "Stardew Valley 1.6.15",
        }
      : null);
  const status: CompatStatus = seed ? seed.status : s.latest_version ? "ok" : "unknown";
  const summary = seed ? seed.summary : status === "ok" ? "use latest version." : null;
  const links = summary ? compatLinks(summary, status) : [];
  if (seed?.unofficial && !links.some((l) => l.url === seed.unofficial!.url))
    links.unshift({ label: `非官方修复版 ${seed.unofficial.version}`, url: seed.unofficial.url, kind: "unofficial" });
  const plain = summary ? plainSummary(summary) : "";
  return {
    status,
    summary,
    summary_zh: (plain && (compatZhCache.get(plain) ?? null)) || null,
    explain_zh: compatExplain(status, links, seed?.broke_in ?? null),
    broke_in: seed?.broke_in ?? null,
    links,
    unofficial_version: seed?.unofficial?.version ?? null,
    unofficial_url: seed?.unofficial?.url ?? null,
    suggested_is_unofficial: !!seed?.unofficial,
    has_unofficial_update: !!seed?.unofficial && cmpVer(seed.unofficial.version, s.installed_version) > 0,
    is_problem: isCompatProblem(status),
  };
}

export function compatMatches(c: SmapiCompat, filter: string | null | undefined): boolean {
  if (!filter || filter === "all") return true;
  if (filter === "problem") return c.is_problem;
  if (filter === "unofficial") return c.status === "unofficial" || !!c.unofficial_url;
  if (filter === "attention") return c.is_problem || c.status === "workaround" || c.status === "unofficial";
  return c.status === filter;
}

export function needsCompatTranslation(c: SmapiCompat): boolean {
  if (!c.summary || c.status === "ok" || c.status === "unknown") return false;
  const t = plainSummary(c.summary);
  return !/^(use latest version|use optional download|broken, not updated yet|broken, not open-source|remove this mod \((obsolete|no longer maintained)\))\.?$/i.test(t);
}

/** translate_compat_summaries 的 mock：把需要翻译的说明写入缓存 */
export function translateCompat(suites: ModSuite[], force: boolean): { translated: number; cached: number } {
  let translated = 0;
  let cached = 0;
  const seen = new Set<string>();
  for (const s of suites) {
    if (!needsCompatTranslation(s.compat)) continue;
    const t = plainSummary(s.compat.summary!);
    if (seen.has(t)) continue;
    seen.add(t);
    if (!force && compatZhCache.has(t)) {
      cached++;
      continue;
    }
    compatZhCache.set(t, COMPAT_ZH[t] ?? `（机翻）${t.replace(/^use /i, "请改用 ").replace(/ instead\.?$/i, "。")}`);
    translated++;
  }
  return { translated, cached };
}

// ─────────────────────────── 缺前置解析 ───────────────────────────

interface KnownDep {
  name: string;
  nexus?: string;
  file?: number;
  version: string;
  github?: string;
  compat?: CompatStatus;
  requires?: { nexus: string; name: string; file: number; version: string }[];
}

/** 模拟 smapi.io /api/v3.0/mods + Nexus modRequirements 的查询结果 */
const KNOWN: Record<string, KnownDep> = {
  "spacechase0.dynamicgameassets": { name: "Dynamic Game Assets", nexus: "9365", file: 101365, version: "1.4.5", compat: "abandoned" },
  "shockah.kokoro": {
    name: "Kokoro", nexus: "18070", file: 118070, version: "3.1.0", compat: "ok",
    requires: [{ nexus: "18071", name: "Shockah's Shared Library", file: 118071, version: "1.2.0" }],
  },
  "spacechase0.spacecore": { name: "SpaceCore", nexus: "1348", file: 160700, version: "1.29.1", compat: "ok" },
  "peacefulend.alternativetextures": { name: "Alternative Textures", nexus: "9246", file: 152200, version: "7.2.1", compat: "ok" },
  "dlx.bundles": { name: "Unlockable Bundles", nexus: "17265", file: 140100, version: "2.4.5", compat: "ok" },
};

export function resolveMissing(graph: DependencyGraphResponse, suites: ModSuite[], accountMode: string, nxmRegistered: boolean): MissingDepsResponse {
  const items: MissingDepItem[] = [];
  const premium = accountMode === "premium";
  const nodes = new Map(graph.nodes.map((n) => [n.id.toLowerCase(), n]));
  for (const i of graph.issues) {
    if ((i.issue_type !== "missing_required" && i.issue_type !== "outdated_dep") || !i.target_id) continue;
    const key = i.target_id.toLowerCase();
    let it = items.find((x) => x.key === key);
    if (!it) {
      const node = nodes.get(key);
      const installed = node?.installed ? node : null;
      const min = suites
        .flatMap((s) => s.components)
        .flatMap((c) => c.dependencies)
        .filter((d) => d.unique_id.toLowerCase() === key && d.minimum_version)
        .map((d) => d.minimum_version!)
        .sort((a, b) => cmpVer(b, a))[0] ?? null;
      it = {
        key, unique_id: i.target_id, name: installed?.display_name ?? i.target_id, reason: i.issue_type === "outdated_dep" ? "outdated" : "missing",
        required_by: [], required_by_keys: [], minimum_version: min, installed_version: installed?.version ?? null, installed_suite_key: installed?.suite_key ?? null,
        depth: 0, found: false, not_found_reason: null, source: null, nexus_mod_id: null, file_id: null, file_name: null, github_repo: null, page_url: null,
        direct_file_url: null, latest_version: null, compat_status: "unknown", can_auto_install: false,
      };
      const k = KNOWN[key];
      if (k) {
        Object.assign(it, {
          name: k.name, found: true, source: k.nexus ? "nexus" : "github", nexus_mod_id: k.nexus ?? null, file_id: k.file ?? null,
          file_name: k.file ? `${k.name} ${k.version}` : null, github_repo: k.github ?? null, latest_version: k.version, compat_status: k.compat ?? "unknown",
          page_url: k.nexus ? `https://www.nexusmods.com/stardewvalley/mods/${k.nexus}` : `https://github.com/${k.github}/releases`,
          direct_file_url: k.nexus && k.file ? `https://www.nexusmods.com/stardewvalley/mods/${k.nexus}?tab=files&file_id=${k.file}` : null,
        });
      } else {
        it.not_found_reason = `smapi.io 的模组数据库里没有「${i.target_id}」这个 ID：可能是作者没登记、模组太新，或者需要它的模组把 ID 写错了。`;
      }
      items.push(it);
    }
    if (!it.required_by.includes(i.mod_name)) it.required_by.push(i.mod_name);
    if (i.suite_key && !it.required_by_keys.includes(i.suite_key)) it.required_by_keys.push(i.suite_key);
  }
  const installedNexus = new Set(suites.map((s) => s.nexus_mod_id).filter(Boolean));
  for (const it of [...items]) {
    const k = KNOWN[it.key];
    for (const r of k?.requires ?? []) {
      if (installedNexus.has(r.nexus)) continue;
      const other = items.find((x) => x.nexus_mod_id === r.nexus);
      if (other) {
        if (!other.required_by.includes(it.name)) other.required_by.push(it.name);
        continue;
      }
      items.push({
        key: `nexus:${r.nexus}`, unique_id: null, name: r.name, reason: "transitive", required_by: [it.name], required_by_keys: [it.key], minimum_version: null,
        installed_version: null, installed_suite_key: null, depth: it.depth + 1, found: true, not_found_reason: null, source: "nexus", nexus_mod_id: r.nexus,
        file_id: r.file, file_name: `${r.name} ${r.version}`, github_repo: null, page_url: `https://www.nexusmods.com/stardewvalley/mods/${r.nexus}`,
        direct_file_url: `https://www.nexusmods.com/stardewvalley/mods/${r.nexus}?tab=files&file_id=${r.file}`, latest_version: r.version, compat_status: "unknown", can_auto_install: false,
      });
    }
  }
  for (const i of items) i.can_auto_install = i.found && (i.source === "github" || (premium && i.source === "nexus" && i.file_id != null));
  items.sort((a, b) => Number(b.found) - Number(a.found) || a.depth - b.depth || a.name.localeCompare(b.name));
  return {
    items, total: items.length, installable: items.filter((i) => i.found).length, not_found: items.filter((i) => !i.found).length,
    nexus_account_mode: accountMode, nxm_registered: nxmRegistered, errors: [],
  };
}

// ─────────────────────────── 日志医生规则库（mock 输出） ───────────────────────────

export function mockLogIssues(find: (name: string) => ModSuite | undefined, historical: boolean): SmapiLogIssue[] {
  const key = (n: string) => find(n)?.suite_key ?? null;
  const keys = (...ns: string[]) => ns.map(key).filter((k): k is string => !!k);
  const issue = (p: Partial<SmapiLogIssue> & Pick<SmapiLogIssue, "rule_id" | "title_zh" | "what_zh" | "cause_zh" | "fix_zh" | "fix_kind">): SmapiLogIssue => ({
    severity: "error", fix_suite_keys: [], suite_keys: [], mod_names: [], target_ids: [], count: 1, line_numbers: [], sample: "", ...p,
  });
  const out: SmapiLogIssue[] = [
    issue({
      rule_id: "missing_dependency", title_zh: "缺少前置模组", what_zh: "「Dynamic Game Assets 物品包」没有加载，因为它需要的前置模组没装。",
      cause_zh: "「Dynamic Game Assets 物品包」需要「spacechase0.DynamicGameAssets」。", fix_zh: "把「spacechase0.DynamicGameAssets」装上（或启用），再重新进游戏。",
      fix_kind: "install_dependency", suite_keys: keys("Dynamic Game Assets 物品包"), mod_names: ["Dynamic Game Assets 物品包"], target_ids: ["spacechase0.DynamicGameAssets"],
      line_numbers: [412], sample: "Dynamic Game Assets 物品包 1.0.2 because it requires mods which aren't installed (spacechase0.DynamicGameAssets).",
    }),
    issue({
      rule_id: "duplicate_mod", title_zh: "同一个模组装了两份", what_zh: "「Shop Tile Framework」装了不止一份，SMAPI 一份都不加载。",
      cause_zh: "重复的文件夹：Mods/[1]功能性/ShopTileFramework、Mods/[1]功能性/ShopTileFramework - 副本。", fix_zh: "只留一份（通常保留新的），把多余的那份停用或卸载。",
      fix_kind: "disable_duplicate", suite_keys: keys("Shop Tile Framework"), fix_suite_keys: keys("Shop Tile Framework"), mod_names: ["Shop Tile Framework"], line_numbers: [431],
      sample: "Shop Tile Framework because you have multiple copies of this mod installed.",
    }),
    issue({
      rule_id: "dependency_too_old", title_zh: "前置模组版本太旧", what_zh: "「Gwen's Medieval Buildings」没有加载，因为它的前置版本太低。",
      cause_zh: "「Gwen's Medieval Buildings」需要更新版本的「Alternative Textures」（至少 7.2.0）。", fix_zh: "先把这个前置更新到要求的版本，再进游戏。",
      fix_kind: "update_mod", suite_keys: keys("Gwen's Medieval Buildings"), fix_suite_keys: keys("Alternative Textures"), mod_names: ["Gwen's Medieval Buildings"],
      target_ids: ["Alternative Textures|7.2.0"], line_numbers: [2210], sample: "Gwen's Medieval Buildings 2.0.1 because it needs newer versions of some mods: Alternative Textures (needs 7.2.0 or later).",
    }),
    issue({
      rule_id: "smapi_too_old", title_zh: "SMAPI 版本太旧", what_zh: "「Calcifer」需要 SMAPI 4.6.0 或更新版本，当前的 SMAPI 太旧，所以没加载。",
      cause_zh: "SMAPI 本身版本落后。", fix_zh: "去 smapi.io 下载最新版 SMAPI，运行安装程序覆盖安装即可，模组不用动。",
      fix_kind: "update_smapi", suite_keys: keys("Calcifer"), mod_names: ["Calcifer"], target_ids: ["4.6.0"], line_numbers: [3105], sample: "Calcifer 1.3.0 because it needs SMAPI 4.6.0 or later.",
    }),
    issue({
      rule_id: "event_error", title_zh: "模组在游戏里反复报错", what_zh: "「Better Junimos」在游戏运行时（GameLoop.UpdateTicked）出错（出现了 37 次）。",
      cause_zh: "问题出在「Better Junimos」。", fix_zh: "先更新这个模组；还在报错就暂时停用它，并把日志发给作者。",
      fix_kind: "view_compat", suite_keys: keys("Better Junimos"), fix_suite_keys: keys("Better Junimos"), mod_names: ["Better Junimos"], target_ids: ["GameLoop.UpdateTicked"],
      count: 37, line_numbers: [5101, 5104, 5107], sample: "This mod failed in the GameLoop.UpdateTicked event. Technical details:\nSystem.NullReferenceException: Object reference not set to an instance of an object.",
    }),
    issue({
      rule_id: "asset_conflict", title_zh: "两个模组抢着替换同一个资源", what_zh: "「Nyapu's Portraits」、「Seasonal Cute Characters (SCC)」都想整个替换「Portraits/Abigail」，SMAPI 只好两个都不用，改用原版。",
      cause_zh: "「Nyapu's Portraits」、「Seasonal Cute Characters (SCC)」互相冲突。", fix_zh: "两个里只留一个：停用其中一个即可。",
      fix_kind: "disable_conflict", suite_keys: keys("Nyapu's Portraits", "Seasonal Cute Characters (SCC)"), fix_suite_keys: keys("Nyapu's Portraits", "Seasonal Cute Characters (SCC)"),
      mod_names: ["Nyapu's Portraits", "Seasonal Cute Characters (SCC)"], target_ids: ["Portraits/Abigail"], line_numbers: [2801],
      sample: "Multiple mods want to provide the 'Portraits/Abigail' asset: Content Patcher (for the 'Nyapu's Portraits' content pack), Seasonal Cute Characters (SCC).",
    }),
    issue({
      rule_id: "config_error", title_zh: "模组设置文件坏了", what_zh: "「Generic Mod Config Menu」的设置文件 config.json 格式有误，读不出来。",
      cause_zh: "「Generic Mod Config Menu」的 config.json 被改坏了。", fix_zh: "打开它的设置页检查一下；改不好就把 config.json 删掉，进一次游戏会自动重建。",
      fix_kind: "open_config", suite_keys: keys("Generic Mod Config Menu"), fix_suite_keys: keys("Generic Mod Config Menu"), mod_names: ["Generic Mod Config Menu"], line_numbers: [902],
      sample: "Can't parse JSON file at ...\\Mods\\GenericModConfigMenu\\config.json. This doesn't seem to be valid JSON.",
    }),
    issue({
      rule_id: "cp_token", severity: "warning", title_zh: "内容包用了不存在的变量", what_zh: "「Stardew Valley Expanded」里用到的「SeasonalTheme」找不到（出现了 4 次），相关改动没有生效。",
      cause_zh: "「Stardew Valley Expanded」依赖的某个前置没装，或者内容包版本和前置不匹配。", fix_zh: "检查这个内容包的前置是否齐全，再更新它到最新版。",
      fix_kind: "open_mod", suite_keys: keys("Stardew Valley Expanded"), fix_suite_keys: keys("Stardew Valley Expanded"), mod_names: ["Stardew Valley Expanded"], target_ids: ["SeasonalTheme"],
      count: 4, line_numbers: [1877, 1878, 1880, 1881], sample: "Ignored Stardew Valley Expanded > EditImage Maps/springobjects: the FromFile field is invalid: '{{SeasonalTheme}}' can't be used as a token.",
    }),
    issue({
      rule_id: "mod_update_available", severity: "info", title_zh: "有模组出了新版", what_zh: "SMAPI 提醒：「Content Patcher」、「Lookup Anything」有新版本。",
      cause_zh: "这些模组有更新可用。", fix_zh: "到「更新」页一起更新。", fix_kind: "update_mod", suite_keys: keys("Content Patcher", "Lookup Anything"),
      fix_suite_keys: keys("Content Patcher", "Lookup Anything"), mod_names: ["Content Patcher", "Lookup Anything"], target_ids: ["2.9.1"], count: 2, line_numbers: [3121, 3122],
      sample: "Content Patcher 2.9.1: https://www.nexusmods.com/stardewvalley/mods/1915",
    }),
  ];
  if (stressEnabled()) {
    out.unshift(
      issue({
        rule_id: "mod_needs_update", title_zh: "模组需要更新适配", what_zh: `「[CP]${NO_SPACE}」调用了游戏里已经不存在的代码（出现了 9999 次），说明它是给旧版本游戏写的。`,
        cause_zh: `「[CP]${NO_SPACE}」没跟上游戏更新。`, fix_zh: "更新这个模组；没有新版的话看看兼容状态里有没有修复版，或先停用它。",
        fix_kind: "update_mod", suite_keys: keys(`[CP]${NO_SPACE}`), fix_suite_keys: keys(`[CP]${NO_SPACE}`), mod_names: [`[CP]${NO_SPACE}`], count: 9999, line_numbers: [1],
        sample: `System.MissingMethodException: Method not found: '${NO_SPACE}.${NO_SPACE}()'`,
      }),
    );
  }
  return historical ? out.slice(0, 3) : out;
}
