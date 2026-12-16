// 角色换装（NPC 外观选择）的大白话：套名、「立绘 / 行走图 / 两者都有」、失效提示里的角色名。
// 原则：界面上不出现 option_id、suite_key 这类内部字段。
import type { NpcLookCleanedChoice, NpcLookNpcSummary, NpcLookSetSummary } from "./ipc-types";

export type LookKind = "both" | "portrait" | "sprite";

/** 能换装：立绘或行走图至少有两套可选，或者有可选的 Portraiture 高清立绘 */
export const lookSwitchable = (it: Pick<NpcLookNpcSummary, "portrait_option_count" | "sprite_option_count"> & { hd_option_count?: number }) =>
  it.portrait_option_count >= 2 || it.sprite_option_count >= 2 || (it.hd_option_count ?? 0) >= 1;

/** 这一套包含什么 */
export function setCoverText(s: Pick<NpcLookSetSummary, "has_portrait" | "has_sprite">): string {
  if (s.has_portrait && s.has_sprite) return "立绘和行走图";
  return s.has_portrait ? "只有立绘" : "只有行走图";
}

/** 失效提示：按角色合并，例如「阿比盖尔（立绘、行走图）」 */
export function lookCleanedNames(list: NpcLookCleanedChoice[]): string[] {
  const m = new Map<string, { name: string; kinds: Set<string> }>();
  for (const c of list) {
    const cur = m.get(c.npc_id) ?? { name: c.display_name || c.npc_id, kinds: new Set<string>() };
    cur.kinds.add(c.kind === "sprite" ? "行走图" : c.kind === "hd" ? "高清立绘" : "立绘");
    m.set(c.npc_id, cur);
  }
  return [...m.values()].map((v) => `${v.name}（${["立绘", "行走图", "高清立绘"].filter((k) => v.kinds.has(k)).join("、")}）`);
}

/** 卡片角标：自定义过的显示当前用的那一套；立绘、行走图选了不同的套时写「自己搭配」 */
export function customLookName(it: NpcLookNpcSummary): string | null {
  if (!it.has_custom_choice) return null;
  const name = (id: string | null) => (id ? (it.sets.find((s) => s.id === id)?.name ?? null) : null);
  const p = it.selected_portrait_id;
  const s = it.selected_sprite_id;
  if (p && s && p !== s) return "自己搭配";
  if (!p && !s && it.selected_hd_id) return it.selected_hd_id === "vanilla" ? "不用高清" : "高清立绘";
  return name(p ?? s) ?? "已自定义";
}

/** 变体标签：去掉「默认」，按出现顺序去重 */
export function variantChips(labels: string[]): string[] {
  const out: string[] = [];
  for (const l of labels) {
    const t = l.trim();
    if (!t || t === "默认" || out.includes(t)) continue;
    out.push(t);
  }
  return out;
}

/** 「全员换成…」里每一套能覆盖多少位角色 */
export interface BulkSet {
  id: string;
  name: string;
  /** 有这一套（立绘或行走图）的角色 */
  both: number;
  /** 有这一套立绘的角色 */
  portrait: number;
  /** 有这一套行走图的角色 */
  sprite: number;
  /** 这一套只有立绘或只有行走图的角色（整套换时缺的那一类回到默认） */
  oneSided: number;
}

export function bulkSets(items: NpcLookNpcSummary[]): BulkSet[] {
  const m = new Map<string, BulkSet>();
  for (const it of items) {
    for (const s of it.sets) {
      const cur = m.get(s.id) ?? { id: s.id, name: s.name, both: 0, portrait: 0, sprite: 0, oneSided: 0 };
      cur.both++;
      if (s.has_portrait) cur.portrait++;
      if (s.has_sprite) cur.sprite++;
      if (s.has_portrait !== s.has_sprite) cur.oneSided++;
      m.set(s.id, cur);
    }
  }
  return [...m.values()].sort((a, b) => b.both - a.both || a.name.localeCompare(b.name, "zh-Hans-CN"));
}

export const bulkCount = (s: BulkSet, kind: LookKind) => (kind === "both" ? s.both : kind === "portrait" ? s.portrait : s.sprite);

/** V1.5 P 节：高清立绘来源的大白话 */
export function hdSourceText(kind: string): string {
  switch (kind) {
    case "direct_folder":
      return "Portraiture 里的立绘文件夹";
    case "content_pack":
      return "Portraiture 立绘包模组";
    case "hdp_aggregate":
      return "HD Portraits 整合";
    case "hdp_sideload":
      return "HD Portraits 格式的立绘包";
    default:
      return "高清立绘";
  }
}

/** 版本号比较（只比数字段），a < b 返回负数 */
export function cmpVersion(a: string | null | undefined, b: string | null | undefined): number {
  const pa = (a ?? "0").split(/[.+-]/).map((x) => parseInt(x, 10) || 0);
  const pb = (b ?? "0").split(/[.+-]/).map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d;
  }
  return 0;
}
