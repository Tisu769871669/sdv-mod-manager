// 本地即时搜索：中文名 / 英文名 / 作者 / 分类 / 标签 / 简介 / N 网尾号 / 拼音首字母 / 英文词首字母。
// 拼音首字母基于浏览器内置 ICU 中文排序（Intl.Collator zh），零依赖、无需打包字典。
import type { ModSuite } from "../lib/ipc-types";

const LETTERS = "ABCDEFGHJKLMNOPQRSTWXYZ";
const BOUNDS = "阿八嚓哒妸发旮哈讥咔垃痳拏噢妑七呥扨它穵夕丫帀";
let collator: Intl.Collator | null = null;
const cache = new Map<string, string>();

function cjkInitial(ch: string): string {
  const hit = cache.get(ch);
  if (hit !== undefined) return hit;
  collator ??= new Intl.Collator("zh-Hans-CN", { sensitivity: "base" });
  let out = "";
  for (let i = BOUNDS.length - 1; i >= 0; i--) {
    if (collator.compare(ch, BOUNDS[i]) >= 0) {
      out = LETTERS[i].toLowerCase();
      break;
    }
  }
  cache.set(ch, out);
  return out;
}

const CJK = /[一-鿿]/;

/** 「星露谷 Stardew Valley Expanded」→ "xlgsve" */
export function initials(text: string): string {
  let out = "";
  const words = text.split(/[\s\-_:()（）[\]【】·.,'’&/]+/);
  for (const w of words) {
    if (!w) continue;
    if (CJK.test(w)) {
      for (const ch of w) {
        if (CJK.test(ch)) out += cjkInitial(ch);
        else if (/[a-z0-9]/i.test(ch)) out += ch.toLowerCase();
      }
    } else if (/^[a-z0-9]/i.test(w)) {
      out += w[0].toLowerCase();
    }
  }
  return out;
}

export interface SearchIndexEntry {
  hay: string;
  ini: string;
}

const indexCache = new WeakMap<ModSuite, SearchIndexEntry>();

export function indexOf(s: ModSuite): SearchIndexEntry {
  let e = indexCache.get(s);
  if (!e) {
    e = {
      hay: [s.display_name, s.author, s.category, s.primary_unique_id, s.nexus_mod_id ?? "", s.summary_zh ?? "", ...s.tags]
        .join("\u0001")
        .toLowerCase(),
      ini: initials(s.display_name),
    };
    indexCache.set(s, e);
  }
  return e;
}

/** 多关键词（空格分隔）全部命中才算匹配；纯字母关键词同时匹配拼音/英文首字母。 */
export function matchSuite(s: ModSuite, query: string): boolean {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  const e = indexOf(s);
  return q.split(/\s+/).every((t) => e.hay.includes(t) || (/^[a-z]+$/.test(t) && t.length >= 2 && e.ini.includes(t)));
}

/** 搜索结果排序分：名称开头命中 > 首字母开头命中 > 名称包含 > 其它字段命中 */
export function scoreSuite(s: ModSuite, query: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const name = s.display_name.toLowerCase();
  const ini = indexOf(s).ini;
  if (name.startsWith(q)) return 0;
  if (ini === q) return 1;
  if (ini.startsWith(q)) return 2;
  if (name.includes(q)) return 3;
  if (ini.includes(q)) return 4;
  return 5;
}
