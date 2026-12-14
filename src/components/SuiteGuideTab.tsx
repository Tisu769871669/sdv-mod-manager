import { useEffect, useRef, useState, type ReactNode } from "react";
import { BookOpen, ChevronDown, ChevronRight, CloudDownload, FileText, Keyboard, Lightbulb, NotebookPen, Save, TriangleAlert } from "lucide-react";
import type { ModHotkeyItem, SuiteGuideResponse } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { cx, formatBeijingClock } from "../lib/format";
import { useToast } from "./overlays";
import { Keycaps } from "./HotkeyDirectoryModal";
import { Button, ErrorState, LoadingBlock } from "./ui";

const NOTE_MAX = 2000;

function Section({ icon, title, extra, children }: { icon: ReactNode; title: string; extra?: ReactNode; children: ReactNode }) {
  return (
    <section className="card p-3.5">
      <h4 className="mb-2.5 flex items-center gap-1.5 text-[12.5px] font-semibold text-ink-soft">
        {icon}
        {title}
        {extra && <span className="ml-auto text-[11px] font-normal text-ink-mute">{extra}</span>}
      </h4>
      {children}
    </section>
  );
}

/** 「简介」页签：功能简介 + 小白上手提示 + 键盘帽快捷键 + 我的中文笔记 + 本地 README */
export function SuiteGuideTab({
  suiteKey,
  nexusModId,
  suiteEnabled,
  onJumpConfig,
}: {
  suiteKey: string;
  nexusModId: string | null;
  suiteEnabled: boolean;
  onJumpConfig: () => void;
}) {
  const toast = useToast();
  const [guide, setGuide] = useState<SuiteGuideResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [tick, setTick] = useState(0);
  const [fetching, setFetching] = useState(false);
  const [note, setNote] = useState("");
  const savedNote = useRef("");
  const [saving, setSaving] = useState(false);
  const [savedAt, setSavedAt] = useState<number | null>(null);
  const [readmeOpen, setReadmeOpen] = useState(false);
  const noteRef = useRef(note);
  noteRef.current = note;

  // 关闭抽屉 / 切换页签时，未保存的笔记静默落盘，避免丢字
  useEffect(
    () => () => {
      if (noteRef.current !== savedNote.current) void api.saveSuiteNote({ suite_key: suiteKey, note: noteRef.current }).catch(() => undefined);
    },
    [suiteKey],
  );

  useEffect(() => {
    let alive = true;
    setError(null);
    api
      .getSuiteGuide({ suite_key: suiteKey, fetch_remote_summary: false })
      .then((g) => {
        if (!alive) return;
        setGuide(g);
        setNote(g.user_note);
        savedNote.current = g.user_note;
      })
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [suiteKey, tick]);

  const fetchSummary = async () => {
    setFetching(true);
    try {
      const g = await api.getSuiteGuide({ suite_key: suiteKey, fetch_remote_summary: true });
      setGuide((prev) => (prev ? { ...prev, nexus_summary: g.nexus_summary } : g));
      if (g.nexus_summary) toast.success("已拉取 Nexus 简介");
      else toast.info("Nexus 上暂无简介");
    } catch (e) {
      toast.error("拉取 Nexus 简介失败", e);
    } finally {
      setFetching(false);
    }
  };

  const saveNote = async (silent = false) => {
    if (note === savedNote.current) return;
    setSaving(true);
    try {
      const r = await api.saveSuiteNote({ suite_key: suiteKey, note });
      savedNote.current = note;
      setSavedAt(Date.now());
      if (!silent) toast.success("笔记已保存", r.message ?? undefined);
    } catch (e) {
      toast.error("保存笔记失败", e);
    } finally {
      setSaving(false);
    }
  };

  if (error && !guide) return <ErrorState error={error} title="读取上手指南失败" onRetry={() => setTick((t) => t + 1)} className="m-4" />;
  if (!guide) return <LoadingBlock rows={4} label="正在整理上手指南…" />;

  const dirty = note !== savedNote.current;
  const conflicts = guide.hotkeys.filter((h) => h.conflict_with.length > 0).length;

  return (
    <div className="space-y-3 p-4" data-testid="suite-guide">
      {/* 功能简介 */}
      <Section icon={<BookOpen className="size-3.5" />} title="功能简介" extra={`${guide.author} · v${guide.installed_version}`}>
        {guide.nexus_summary ? (
          <p className="text-[13px] leading-relaxed text-ink">{guide.nexus_summary}</p>
        ) : nexusModId ? (
          <div className="flex items-center gap-2 rounded-lg border border-dashed border-line-strong bg-canvas px-3 py-2">
            <span className="flex-1 text-[12px] text-ink-mute">还没有中文简介，可从 Nexus 拉取作者写的 Mod 介绍</span>
            <Button size="xs" variant="soft" icon={<CloudDownload className="size-3" />} loading={fetching} onClick={fetchSummary}>
              拉取 Nexus 简介
            </Button>
          </div>
        ) : null}
        {guide.manifest_description && (
          <blockquote className={cx("border-l-2 border-line-strong pl-2.5 text-[12px] leading-relaxed text-ink-soft italic select-text", (guide.nexus_summary || nexusModId) && "mt-2.5")}>
            {guide.manifest_description}
            <span className="ml-1.5 text-[10.5px] text-ink-faint not-italic">— manifest.json</span>
          </blockquote>
        )}
      </Section>

      {/* 小白上手提示 */}
      {guide.beginner_tips.length > 0 && (
        <Section icon={<Lightbulb className="size-3.5" />} title="小白上手提示">
          <ul className="space-y-1.5">
            {guide.beginner_tips.map((t) => (
              <li key={t} className="flex items-start gap-2 rounded-lg border border-pine-line bg-pine-soft/70 px-2.5 py-1.5 text-[12.5px] leading-relaxed text-pine">
                <span className="mt-[7px] size-1.5 shrink-0 rounded-full bg-pine" />
                {t}
              </li>
            ))}
          </ul>
        </Section>
      )}

      {/* 快捷键键盘帽 */}
      <Section
        icon={<Keyboard className="size-3.5" />}
        title="快捷键"
        extra={guide.hotkeys.length > 0 ? (conflicts > 0 ? <span className="font-medium text-clay">{conflicts} 个按键与其他 Mod 冲突</span> : "点击按键直接去「模组配置」改键") : undefined}
      >
        {guide.hotkeys.length === 0 ? (
          <p className="rounded-lg bg-canvas px-3 py-2.5 text-[12px] text-ink-mute">未在 config.json 中发现快捷键设置（大多数美化 / 内容包无需按键）</p>
        ) : (
          <div className="space-y-1.5">
            {guide.hotkeys.map((h) => (
              <HotkeyRow key={h.unique_id + h.config_key} h={h} suiteEnabled={suiteEnabled} onClick={onJumpConfig} />
            ))}
          </div>
        )}
      </Section>

      {/* 我的中文笔记 */}
      <Section
        icon={<NotebookPen className="size-3.5" />}
        title="我的中文笔记"
        extra={saving ? "保存中…" : dirty ? "未保存" : savedAt ? `已保存 · ${formatBeijingClock(savedAt)}` : note ? "已保存" : "仅保存在本机"}
      >
        <textarea
          value={note}
          maxLength={NOTE_MAX}
          onChange={(e) => setNote(e.target.value)}
          onBlur={(e) => {
            // 直接点「保存笔记」时交给按钮处理（显示保存成功提示）
            if ((e.relatedTarget as HTMLElement | null)?.dataset.noteSave) return;
            void saveNote(true);
          }}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === "s") {
              e.preventDefault();
              void saveNote();
            }
          }}
          rows={3}
          placeholder="记一句大白话备忘，比如：按 F1 查物品喜好 / 仅单人档开启"
          className="field h-auto min-h-[72px] resize-y py-2 leading-relaxed"
          aria-label="我的中文笔记"
        />
        <div className="mt-2 flex items-center gap-2">
          <span className="num text-[11px] text-ink-faint">
            {note.length} / {NOTE_MAX} · 失焦自动保存 · Ctrl+S
          </span>
          <Button data-note-save="1" size="xs" variant={dirty ? "primary" : "secondary"} className="ml-auto" icon={<Save className="size-3" />} loading={saving} disabled={!dirty} onClick={() => saveNote()}>
            保存笔记
          </Button>
        </div>
      </Section>

      {/* 本地 README */}
      {guide.readme_excerpt && (
        <section className="card overflow-hidden">
          <button
            type="button"
            aria-expanded={readmeOpen}
            onClick={() => setReadmeOpen((v) => !v)}
            className="flex w-full items-center gap-1.5 px-3.5 py-2.5 text-left text-[12.5px] font-semibold text-ink-soft hover:bg-linen/50"
          >
            <FileText className="size-3.5" />
            本地说明文档 ({guide.readme_filename ?? "README"})
            <span className="ml-auto text-ink-faint">{readmeOpen ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}</span>
          </button>
          {readmeOpen && (
            <pre className="scroll-thin max-h-[320px] overflow-auto border-t border-line bg-canvas px-3.5 py-3 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap text-ink-soft select-text">
              {guide.readme_excerpt}
            </pre>
          )}
        </section>
      )}
    </div>
  );
}

function HotkeyRow({ h, suiteEnabled, onClick }: { h: ModHotkeyItem; suiteEnabled: boolean; onClick: () => void }) {
  const conflict = h.conflict_with.length > 0;
  return (
    <button
      type="button"
      onClick={onClick}
      title="点击跳转到「模组配置」改键"
      className={cx(
        "flex w-full items-center gap-3 rounded-lg border px-2.5 py-2 text-left transition-colors",
        conflict ? "border-clay-line bg-clay-soft/40 hover:bg-clay-soft/70" : "border-line bg-surface hover:border-line-strong hover:bg-linen/40",
      )}
    >
      <span className="w-[176px] shrink-0">
        <Keycaps binding={h.is_unbound ? "None" : h.binding} tone={conflict ? "clay" : h.is_unbound ? "mute" : "default"} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[12.5px] font-medium text-ink">{h.label_zh ?? h.config_key}</span>
        <span className="num block truncate text-[10.5px] text-ink-mute">
          {h.component_name} · {h.config_key}
        </span>
      </span>
      {conflict && (
        <span className="inline-flex shrink-0 items-center gap-1 rounded-full bg-clay px-2 py-0.5 text-[11px] font-semibold text-white">
          <TriangleAlert className="size-3" />
          {suiteEnabled ? `与 ${h.conflict_with.join("、")} 抢键！` : `启用后将与 ${h.conflict_with.join("、")} 抢键`}
        </span>
      )}
    </button>
  );
}
