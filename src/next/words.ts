// 给玩家看的「人话」标签
import type { ModSuite } from "../lib/ipc-types";
import type { Tone } from "../components/ui";
import { COMPAT_STATUS, compatNeedsAttention } from "../lib/labels";

export function zhLabel(s: ModSuite): { label: string; tone: Tone; hint: string } | null {
  switch (s.localization_mode) {
    case "builtin_i18n":
      return { label: "自带中文", tone: "neutral", hint: "作者自带中文翻译" };
    case "overlay_translation":
      return { label: "已装汉化", tone: "neutral", hint: "中文来自单独下载的汉化文件" };
    case "standalone_translation_mod":
      return { label: "汉化包", tone: "neutral", hint: "这是给别的模组用的汉化" };
    case "native_cn":
      return { label: "中文模组", tone: "neutral", hint: "作者原版就是中文" };
    case "direct_content_cn":
      return { label: "可能直改了中文", tone: "neutral", hint: "这个模组可能把中文直接写进了原文件。这只是扫描时的初步判断，更新时管家会逐个文件再核对一次，真会丢中文才会停下来问你" };
    default:
      return null;
  }
}

export interface StatusChip {
  label: string;
  tone: Tone;
  hint?: string;
}

export function statusChips(s: ModSuite): StatusChip[] {
  const out: StatusChip[] = [];
  if (s.parent_disabled) out.push({ label: "随父模组停用", tone: "warning", hint: parentDisabledHint(s.disabled_parent_name) });
  if (s.missing_dep_count > 0) out.push({ label: `缺 ${s.missing_dep_count} 个前置`, tone: "danger", hint: "缺少它依赖的模组，进游戏不会生效" });
  const compat = s.compat?.status;
  if (compat && compatNeedsAttention(compat)) out.push({ label: COMPAT_STATUS[compat].short, tone: COMPAT_STATUS[compat].tone, hint: s.compat.explain_zh || COMPAT_STATUS[compat].hint });
  if (s.smapi_log_error_count > 0) out.push({ label: "上次报错", tone: "danger", hint: `上次游戏中报错 ${s.smapi_log_error_count} 次` });
  if (s.dual_track_status === "translation_lagging") out.push({ label: "有新版 · 汉化未跟上", tone: "warning" });
  else if (s.has_base_update) out.push({ label: `有新版 ${s.latest_version ?? ""}`.trim(), tone: "accent" });
  else if (s.dual_track_status === "translation_only_update") out.push({ label: "汉化有新版", tone: "accent" });
  if (s.deferred_until_translation) out.push({ label: "暂缓更新", tone: "neutral", hint: "等汉化跟上再更新" });
  return out;
}

export function stateWord(s: ModSuite) {
  if (s.parent_disabled) return "随父模组停用";
  return s.enabled_state === "enabled" ? "已启用" : s.enabled_state === "partial" ? "部分启用" : "已停用";
}

/** V1.5 F5-2：随父模组停用的说明 */
export function parentDisabledHint(parent: string | null | undefined) {
  return `它放在「${parent || "外层文件夹"}」里面，外面这个停用了，游戏就不会加载它；把「${parent || "外层文件夹"}」启用后它才会生效`;
}
