// V1.2 · 本次更新内容（Changelog）：更新队列卡片内的可折叠面板 + 时光机安装事务的历史记录条
import { useState } from "react";
import { ChevronDown, ChevronRight, CloudDownload, ExternalLink, FileClock, Languages, ScrollText } from "lucide-react";
import type { ChangelogVersionBlock, JobRecord, QueueItem, SuiteChangelogResponse } from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { cx, formatBeijingDate } from "../lib/format";
import { useToast } from "./overlays";
import { Button, SourcePill, VersionJump } from "./ui";

/** nexus_graphql / nexus_rest → Nexus，github_release → GitHub */
export function changelogSourcePill(source: string | null | undefined): string | null {
  if (!source) return null;
  if (source.startsWith("nexus")) return "nexus";
  if (source.startsWith("github")) return "github";
  return source;
}

interface ZhSection {
  header: string | null;
  lines: string[];
}

const VERSION_HEADER = /^(?:#+\s*)?(?:【\s*)?v?\d+(?:\.[\w-]+)+(?:\s*】)?\s*[:：]?$/i;

/** 解析中文译文：版本小标题（v1.2.3 / ## 1.2.3 / 【v1.2.3】）分段，其余行去掉 - • * 前缀作为要点 */
export function parseZhChangelog(text: string | null | undefined): ZhSection[] {
  if (!text) return [];
  const out: ZhSection[] = [];
  let cur: ZhSection = { header: null, lines: [] };
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line) continue;
    if (VERSION_HEADER.test(line)) {
      if (cur.header || cur.lines.length) out.push(cur);
      cur = { header: line.replace(/^#+\s*|[【】:：\s]/g, ""), lines: [] };
      continue;
    }
    cur.lines.push(line.replace(/^[-•*·]\s*/, ""));
  }
  if (cur.header || cur.lines.length) out.push(cur);
  return out;
}

function Bullets({ lines, tone = "ink" }: { lines: string[]; tone?: "ink" | "soft" }) {
  return (
    <ul className="space-y-1">
      {lines.map((l, i) => (
        <li key={`${i}-${l}`} className={cx("flex items-start gap-2 text-[12.5px] leading-relaxed select-text", tone === "ink" ? "text-ink" : "text-ink-soft")}>
          <span className={cx("mt-[8px] size-1.5 shrink-0 rounded-full", tone === "ink" ? "bg-pine" : "bg-ink-faint")} />
          <span className="min-w-0">{l}</span>
        </li>
      ))}
    </ul>
  );
}

function VersionHeader({ version, date }: { version: string; date?: string | null }) {
  return (
    <p className="num mb-1 flex items-center gap-1.5 text-[11.5px] font-semibold text-ink-soft">
      <span className="rounded bg-linen px-1.5 py-px">v{version.replace(/^v/i, "")}</span>
      {date && <span className="font-normal text-ink-faint">{formatBeijingDate(date)}</span>}
    </p>
  );
}

export function ChangelogEnglish({ entries }: { entries: ChangelogVersionBlock[] }) {
  return (
    <div className="space-y-2.5">
      {entries.map((e) => (
        <div key={e.version}>
          <VersionHeader version={e.version} date={e.uploaded_at} />
          {e.bullets.length > 0 ? (
            <Bullets lines={e.bullets} tone="soft" />
          ) : (
            <pre className="font-sans text-[12px] leading-relaxed whitespace-pre-wrap text-ink-soft select-text">{e.raw_text || "（无文字说明）"}</pre>
          )}
        </div>
      ))}
    </div>
  );
}

export function ChangelogChinese({ text }: { text: string }) {
  const sections = parseZhChangelog(text);
  return (
    <div className="space-y-2.5" data-testid="changelog-zh">
      {sections.map((s, i) => (
        <div key={`${s.header}-${i}`}>
          {s.header && <VersionHeader version={s.header} />}
          <Bullets lines={s.lines} />
        </div>
      ))}
    </div>
  );
}

interface ChangelogState {
  entries: ChangelogVersionBlock[];
  zh: string | null;
  source: string | null;
  fetched: boolean;
}

/** 更新队列卡片：「更新内容（v旧 → v新）」可折叠面板 */
export function QueueChangelogPanel({ item }: { item: QueueItem }) {
  const toast = useToast();
  const initialEntries = item.changelog_entries ?? [];
  const [st, setSt] = useState<ChangelogState>({
    entries: initialEntries,
    zh: item.changelog_zh ?? null,
    source: item.changelog_source ?? null,
    fetched: initialEntries.length > 0 || !!item.changelog_zh,
  });
  const [open, setOpen] = useState(false);
  const [showEn, setShowEn] = useState(false);
  const [fetching, setFetching] = useState(false);
  const [translating, setTranslating] = useState(false);

  const apply = (r: SuiteChangelogResponse) => setSt({ entries: r.entries, zh: r.summary_zh, source: r.source, fetched: true });

  const fetchLog = async (force = false) => {
    setFetching(true);
    try {
      const r = await api.fetchSuiteChangelog({ suite_key: item.suite_key, force_refresh: force });
      apply(r);
      setOpen(true);
    } catch (e) {
      toast.error(`拉取「${item.display_name}」更新内容失败`, e);
    } finally {
      setFetching(false);
    }
  };

  const translate = async () => {
    setTranslating(true);
    try {
      const r = await api.translateSuiteChangelog({ suite_key: item.suite_key, engine: "auto" });
      apply(r);
      setShowEn(false);
      setOpen(true);
      if (!r.summary_zh) toast.info("没有可翻译的更新说明");
    } catch (e) {
      toast.error("翻译更新内容失败", e);
    } finally {
      setTranslating(false);
    }
  };

  const count = st.entries.reduce((n, e) => n + (e.bullets.length || (e.raw_text.trim() ? 1 : 0)), 0);
  const zhCount = parseZhChangelog(st.zh).reduce((n, s) => n + s.lines.length, 0);
  const total = count || zhCount;
  const hasContent = total > 0;
  const range = `v${item.installed_version} → v${item.latest_version ?? "?"}`;
  const pageUrl = item.base_url ?? (item.nexus_mod_id ? `https://www.nexusmods.com/stardewvalley/mods/${item.nexus_mod_id}?tab=logs` : null);

  return (
    <div className="mt-2" data-testid="changelog-panel">
      <div className="flex flex-wrap items-center gap-2">
        {st.fetched ? (
          <button
            type="button"
            aria-expanded={open}
            onClick={() => setOpen((v) => !v)}
            className={cx(
              "inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[11.5px] font-medium transition-colors",
              open ? "border-pine-line bg-pine-soft text-pine" : "border-line bg-canvas text-ink-soft hover:border-line-strong hover:bg-linen/60",
            )}
          >
            {open ? <ChevronDown className="size-3.5" /> : <ChevronRight className="size-3.5" />}
            <ScrollText className="size-3" />
            更新内容（<span className="num">{range}</span>）
            {hasContent ? (
              <span className="num ml-0.5 rounded-full bg-surface px-1.5 text-[10.5px] text-ink-mute">查看本次更新 {total} 条改动</span>
            ) : (
              <span className="ml-0.5 text-[10.5px] text-ink-faint">作者未填写</span>
            )}
          </button>
        ) : (
          <Button size="xs" variant="ghost" className="h-6 border border-dashed border-line-strong text-[11.5px]" icon={<CloudDownload className="size-3" />} loading={fetching} onClick={() => fetchLog()}>
            拉取更新内容（<span className="num">{range}</span>）
          </Button>
        )}
        {st.fetched && <SourcePill source={changelogSourcePill(st.source)} />}
        {st.zh && <span className="rounded border border-pine-line bg-pine-soft px-1.5 text-[10.5px] font-medium text-pine">已译中文</span>}
      </div>

      {open && st.fetched && (
        <div className="mt-1.5 animate-fade-in rounded-lg border border-line bg-canvas px-3 py-2.5">
          {!hasContent ? (
            <div className="flex flex-wrap items-center gap-2 text-[12px] text-ink-mute">
              <FileClock className="size-4 text-ink-faint" />
              <span className="flex-1">作者未在 Nexus/GitHub 填写此版本更新说明</span>
              {pageUrl && (
                <button type="button" onClick={() => openExternalUrl(pageUrl)} className="inline-flex items-center gap-1 text-[11.5px] font-medium text-pine hover:underline">
                  <ExternalLink className="size-3" /> 去 Mod 页面查看
                </button>
              )}
              <Button size="xs" variant="ghost" loading={fetching} onClick={() => fetchLog(true)}>
                重新拉取
              </Button>
            </div>
          ) : (
            <>
              {st.zh ? <ChangelogChinese text={st.zh} /> : <ChangelogEnglish entries={st.entries} />}
              {st.zh && showEn && st.entries.length > 0 && (
                <div className="mt-2.5 border-t border-dashed border-line-strong pt-2.5">
                  <p className="mb-1.5 text-[10.5px] font-semibold tracking-wide text-ink-faint">英文原文</p>
                  <ChangelogEnglish entries={st.entries} />
                </div>
              )}
              <div className="mt-2.5 flex flex-wrap items-center gap-2">
                {!st.zh ? (
                  <Button size="xs" variant="soft" icon={<Languages className="size-3" />} loading={translating} onClick={translate}>
                    译为中文
                  </Button>
                ) : (
                  st.entries.length > 0 && (
                    <Button size="xs" variant="ghost" onClick={() => setShowEn((v) => !v)}>
                      {showEn ? "收起英文原文" : "查看英文原文"}
                    </Button>
                  )
                )}
                <span className="flex-1" />
                <Button size="xs" variant="ghost" icon={<CloudDownload className="size-3" />} loading={fetching} onClick={() => fetchLog(true)}>
                  刷新
                </Button>
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}

// ───────────────────── 时光机：安装事务的历史更新内容 ─────────────────────

export interface JobChangelog {
  suite_key: string;
  display_name: string;
  from_version: string | null;
  to_version: string | null;
  bullets: string[];
  summary_zh: string | null;
}

const str = (v: unknown): string | null => (typeof v === "string" && v.trim() ? v : null);

/** 解析 install 事务 details_json.changelogs；任何格式异常都安全返回 [] */
export function parseJobChangelogs(j: JobRecord): JobChangelog[] {
  if (j.job_type !== "install" || !j.details_json) return [];
  let d: unknown;
  try {
    d = JSON.parse(j.details_json);
  } catch {
    return [];
  }
  const arr = d && typeof d === "object" ? (d as { changelogs?: unknown }).changelogs : null;
  if (!Array.isArray(arr)) return [];
  const out: JobChangelog[] = [];
  for (const raw of arr) {
    if (!raw || typeof raw !== "object") continue;
    const r = raw as Record<string, unknown>;
    const name = str(r.display_name) ?? str(r.suite_key);
    if (!name) continue;
    out.push({
      suite_key: str(r.suite_key) ?? name,
      display_name: name,
      from_version: str(r.from_version),
      to_version: str(r.to_version),
      bullets: Array.isArray(r.bullets) ? r.bullets.filter((b): b is string => typeof b === "string" && !!b.trim()) : [],
      summary_zh: str(r.summary_zh),
    });
  }
  return out;
}

export function JobChangelogToggle({ count, open, onToggle }: { count: number; open: boolean; onToggle: () => void }) {
  return (
    <button
      type="button"
      aria-expanded={open}
      onClick={onToggle}
      className={cx(
        "mt-1 inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[11.5px] font-medium transition-colors",
        open ? "border-pine-line bg-pine-soft text-pine" : "border-line bg-canvas text-ink-soft hover:border-line-strong hover:bg-linen/60",
      )}
    >
      {open ? <ChevronDown className="size-3.5" /> : <ChevronRight className="size-3.5" />}
      <ScrollText className="size-3" />
      查看本次更新内容 (<span className="num">{count}</span> 个 Mod)
    </button>
  );
}

export function JobChangelogList({ logs }: { logs: JobChangelog[] }) {
  return (
    <div className="grid animate-fade-in grid-cols-1 gap-2 xl:grid-cols-2" data-testid="job-changelogs">
      {logs.map((c) => (
        <JobChangelogCard key={`${c.suite_key}-${c.to_version}`} c={c} />
      ))}
    </div>
  );
}

function JobChangelogCard({ c }: { c: JobChangelog }) {
  const [showEn, setShowEn] = useState(false);
  const empty = !c.summary_zh && c.bullets.length === 0;
  return (
    <div className="rounded-lg border border-line bg-canvas px-3 py-2.5">
      <div className="mb-1.5 flex min-w-0 items-center gap-2">
        <span className="truncate text-[12.5px] font-semibold text-ink" title={c.display_name}>
          {c.display_name}
        </span>
        <VersionJump from={c.from_version} to={c.to_version} className="text-[11.5px]" />
        {c.summary_zh && <span className="ml-auto shrink-0 rounded border border-pine-line bg-pine-soft px-1.5 text-[10.5px] font-medium text-pine">中文</span>}
      </div>
      {empty ? (
        <p className="text-[12px] text-ink-mute">作者未填写此版本更新说明</p>
      ) : c.summary_zh ? (
        <>
          <ChangelogChinese text={c.summary_zh} />
          {c.bullets.length > 0 && (
            <>
              <button type="button" onClick={() => setShowEn((v) => !v)} className="mt-1.5 text-[11px] font-medium text-ink-mute hover:text-pine">
                {showEn ? "收起英文原文" : "查看英文原文"}
              </button>
              {showEn && (
                <div className="mt-1.5">
                  <Bullets lines={c.bullets} tone="soft" />
                </div>
              )}
            </>
          )}
        </>
      ) : (
        <Bullets lines={c.bullets} tone="soft" />
      )}
    </div>
  );
}
