// SMAPI 官方兼容状态：列表徽标 + 详情说明卡（大白话说明、中文译文、可点的修复版 / 替代模组链接）
import { useState } from "react";
import { ExternalLink, Languages, ShieldAlert, ShieldCheck, Wrench } from "lucide-react";
import type { CompatLink, SmapiCompat } from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { COMPAT_STATUS, compatNeedsAttention } from "../lib/labels";
import { cx } from "../lib/format";
import { useToast } from "./overlays";
import { Badge, Button } from "./ui";

/** 列表里的小徽标；兼容 / 没记录时不显示，避免噪音 */
export function CompatBadge({ compat, always, className }: { compat: SmapiCompat | null | undefined; always?: boolean; className?: string }) {
  if (!compat) return null;
  if (!always && !compatNeedsAttention(compat.status)) return null;
  const meta = COMPAT_STATUS[compat.status];
  return (
    <Badge size="xs" tone={meta.tone} title={compat.explain_zh || meta.hint} className={className}>
      {meta.short}
    </Badge>
  );
}

const LINK_LABEL: Record<CompatLink["kind"], string> = {
  unofficial: "非官方修复版",
  alternative: "替代模组",
  page: "相关页面",
};

function linkHost(url: string) {
  try {
    const u = new URL(url);
    if (u.hostname.endsWith("nexusmods.com")) return "N 网";
    if (u.hostname === "smapi.io") return "smapi.io 兼容列表";
    if (u.hostname.endsWith("github.com")) return "GitHub";
    return u.hostname.replace(/^www\./, "");
  } catch {
    return "";
  }
}

/** 按钮文字：英文占位词（unofficial update / unofficial version）换成中文 + 网站名 */
function linkText(l: CompatLink) {
  if (l.kind === "page") return `${LINK_LABEL.page}（${linkHost(l.url) || l.label}）`;
  if (l.kind === "unofficial") {
    if (/^非官方/.test(l.label)) return l.label;
    if (/^unofficial (update|version)s?$/i.test(l.label.trim())) return `${LINK_LABEL.unofficial}（${linkHost(l.url) || "外部网站"}）`;
  }
  return `${LINK_LABEL[l.kind]}：${l.label}`;
}

/** 详情抽屉里的兼容说明卡。onChanged 用于翻译后刷新数据。 */
export function CompatPanel({ suiteKey, compat, onChanged, className }: { suiteKey: string; compat: SmapiCompat; onChanged?: () => void; className?: string }) {
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  const meta = COMPAT_STATUS[compat.status];
  const bad = meta.tone === "danger";
  const canTranslate = !!compat.summary && !compat.summary_zh && compat.status !== "ok" && compat.status !== "unknown";
  const translate = async () => {
    setBusy(true);
    try {
      const r = await api.translateCompatSummaries({ suite_keys: [suiteKey] });
      if (r.translated_count + r.cached_count === 0) toast.info("这条说明不用翻译", "上面的中文说明已经讲清楚了");
      else toast.success("已翻译成中文");
      onChanged?.();
    } catch (e) {
      toast.error("翻译失败", e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <section
      data-testid="compat-panel"
      className={cx("rounded-card px-4 py-3", bad ? "bg-danger-soft" : meta.tone === "warning" ? "bg-warning-soft" : "bg-fill", className)}
      aria-label="SMAPI 官方兼容状态"
    >
      <div className="flex min-w-0 flex-wrap items-center gap-2">
        {bad || meta.tone === "warning" ? <ShieldAlert className={cx("size-4 shrink-0", bad ? "text-danger" : "text-warning")} /> : <ShieldCheck className="size-4 shrink-0 text-ink-3" />}
        <span className="shrink-0 text-footnote font-semibold text-ink">官方兼容状态</span>
        <CompatBadge compat={compat} always />
        {compat.broke_in && <span className="min-w-0 truncate text-caption text-ink-3" title={compat.broke_in}>从 {compat.broke_in.replace("Stardew Valley", "星露谷")} 开始</span>}
      </div>
      <p className="mt-1.5 text-callout break-words text-ink">{compat.explain_zh}</p>
      {compat.summary_zh && <p className="mt-1 text-footnote break-words text-ink-2">官方说明：{compat.summary_zh}</p>}
      {compat.links.length > 0 && (
        <div className="mt-2.5 flex flex-wrap gap-1.5">
          {compat.links.map((l) => (
            <Button
              key={l.url}
              size="xs"
              variant={l.kind === "unofficial" ? "tinted" : "secondary"}
              icon={l.kind === "unofficial" ? <Wrench className="size-3" /> : <ExternalLink className="size-3" />}
              className="max-w-full"
              title={`${LINK_LABEL[l.kind]}：${l.label}\n${l.url}`}
              onClick={() => openExternalUrl(l.url)}
            >
              <span className="min-w-0 truncate">
                {linkText(l)}
              </span>
            </Button>
          ))}
        </div>
      )}
      {compat.has_unofficial_update && compat.unofficial_version && (
        <p className="mt-2 text-caption text-ink-2">非官方修复版 <span className="num">{compat.unofficial_version}</span> 比你装的版本新，不是作者本人发布的。</p>
      )}
      {(compat.summary || canTranslate) && (
        <div className="mt-2 flex flex-wrap items-center gap-2">
          {canTranslate && (
            <Button size="xs" variant="ghost" loading={busy} icon={<Languages className="size-3" />} onClick={translate}>
              把官方说明翻译成中文
            </Button>
          )}
          {compat.summary && (
            <details className="min-w-0 text-caption text-ink-3">
              <summary className="cursor-pointer select-none">看英文原文</summary>
              <p className="mt-1 break-words select-text">{compat.summary.replace(/<\/?small>/g, "")}</p>
            </details>
          )}
        </div>
      )}
    </section>
  );
}
