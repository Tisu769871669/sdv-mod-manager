import { useEffect, useRef, useState, type ReactNode } from "react";
import { BookOpen, ChevronDown, ChevronRight, CloudDownload, FileText, Keyboard, Languages, Lightbulb, NotebookPen, PencilLine, RotateCcw, Save, TriangleAlert } from "lucide-react";
import type { ModHotkeyItem, SuiteGuideResponse } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatBeijingClock } from "../lib/format";
import { useToast } from "./overlays";
import { Keycaps } from "./HotkeyDirectoryModal";
import { Button, ErrorState, LoadingBlock, Textarea } from "./ui";
import { engineLabel, SummarySourcePill } from "./SummaryTools";

const NOTE_MAX = 2000;
const SUMMARY_MAX = 600;

/**
 * 卡片头部：图标 + 标题（永不压缩、永不折行）+ 右侧附加信息（单行截断，悬停看全文）。
 * extra 是纯文本时自动作 title；是元素时请传 extraTitle。
 */
function Section({ icon, title, extra, extraTitle, children }: { icon: ReactNode; title: string; extra?: ReactNode; extraTitle?: string; children: ReactNode }) {
  return (
    <section className="card p-5">
      <h4 className="mb-3 flex min-w-0 items-center gap-1.5 text-callout font-semibold text-ink [&_svg]:shrink-0 [&_svg]:text-ink-3">
        {icon}
        <span className="shrink-0 whitespace-nowrap">{title}</span>
        {extra && (
          <span className="ml-auto min-w-0 truncate pl-2 text-caption font-normal text-ink-3" title={extraTitle ?? (typeof extra === "string" ? extra : undefined)}>
            {extra}
          </span>
        )}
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
      setGuide((prev) => (prev ? { ...prev, nexus_summary: g.nexus_summary, summary_zh: g.summary_zh, summary_zh_source: g.summary_zh_source } : g));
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
    <div className="space-y-4 p-5" data-testid="suite-guide">
      {/* 功能简介（V1.2：中文简介优先 + 一键机翻 + 手动编辑 + 英文原文折叠） */}
      <SummaryCard
        guide={guide}
        nexusModId={nexusModId}
        fetching={fetching}
        onFetch={fetchSummary}
        onChange={(patch) => setGuide((prev) => (prev ? { ...prev, ...patch } : prev))}
      />

      {/* 小白上手提示 */}
      {guide.beginner_tips.length > 0 && (
        <Section icon={<Lightbulb className="size-3.5" />} title="怎么用">
          <ul className="space-y-1.5">
            {guide.beginner_tips.map((t) => (
              <li key={t} className="flex items-start gap-2.5 py-1 text-callout leading-relaxed text-ink-2">
                <span className="mt-[9px] size-1 shrink-0 rounded-full bg-ink-4" />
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
        extra={guide.hotkeys.length > 0 ? (conflicts > 0 ? <span className="font-medium text-danger">{conflicts} 个按键与其他模组冲突</span> : "点击按键直接去「模组配置」改键") : undefined}
        extraTitle={conflicts > 0 ? `${conflicts} 个按键与其他模组冲突` : undefined}
      >
        {guide.hotkeys.length === 0 ? (
          <p className="rounded-sm bg-canvas px-3 py-2.5 text-caption text-ink-3">这个模组没有快捷键（美化、内容类模组一般都不需要按键）</p>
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
        <Textarea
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
          className="h-auto min-h-[72px] resize-y py-2 leading-relaxed"
          aria-label="我的中文笔记"
        />
        <div className="mt-2 flex items-center gap-2">
          <span className="num text-caption text-ink-4">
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
            className="flex w-full items-center gap-1.5 px-3.5 py-2.5 text-left text-footnote font-semibold text-ink-2 hover:bg-fill/50"
          >
            <FileText className="size-3.5" />
            本地说明文档 ({guide.readme_filename ?? "README"})
            <span className="ml-auto text-ink-4">{readmeOpen ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}</span>
          </button>
          {readmeOpen && (
            <pre className="scroll-thin max-h-[320px] overflow-auto border-t border-sep bg-canvas px-3.5 py-3 font-mono text-caption leading-relaxed whitespace-pre-wrap text-ink-2 select-text">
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
        "flex w-full items-center gap-3 rounded-sm px-2.5 py-2 text-left transition-colors",
        conflict ? "bg-danger-soft hover:bg-danger-soft/70" : "bg-fill hover:bg-fill-2",
      )}
    >
      <span className="w-[176px] shrink-0">
        <Keycaps binding={h.is_unbound ? "None" : h.binding} tone={conflict ? "danger" : h.is_unbound ? "mute" : "default"} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-footnote font-medium text-ink">{h.label_zh ?? h.config_key}</span>
        <span className="num block truncate text-caption text-ink-3">
          {h.component_name} · {h.config_key}
        </span>
      </span>
      {conflict && (
        <span className="inline-flex shrink-0 items-center gap-1 rounded-full bg-danger px-2 py-0.5 text-caption font-semibold text-on-accent">
          <TriangleAlert className="size-3" />
          {suiteEnabled ? `与 ${h.conflict_with.join("、")} 抢键！` : `启用后将与 ${h.conflict_with.join("、")} 抢键`}
        </span>
      )}
    </button>
  );
}

type SummaryPatch = Pick<SuiteGuideResponse, "summary_zh" | "summary_zh_source" | "nexus_summary">;

function SummaryCard({
  guide,
  nexusModId,
  fetching,
  onFetch,
  onChange,
}: {
  guide: SuiteGuideResponse;
  nexusModId: string | null;
  fetching: boolean;
  onFetch: () => void;
  onChange: (patch: Partial<SummaryPatch>) => void;
}) {
  const { bump } = useApp();
  const toast = useToast();
  const [translating, setTranslating] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [saving, setSaving] = useState(false);
  const [enOpen, setEnOpen] = useState(false);

  const zh = guide.summary_zh?.trim() || null;
  const nexus = guide.nexus_summary?.trim() || null;
  const manifest = guide.manifest_description?.trim() || null;
  // 与中文简介不同的英文原文（Nexus 简介 / manifest 描述），去重
  const originals = [
    nexus && { label: "Nexus 简介", text: nexus },
    manifest && manifest !== nexus && { label: "manifest.json", text: manifest },
  ].filter((x): x is { label: string; text: string } => !!x && x.text !== zh);

  const reloadSummary = async () => {
    const g = await api.getSuiteGuide({ suite_key: guide.suite_key, fetch_remote_summary: false });
    onChange({ summary_zh: g.summary_zh ?? null, summary_zh_source: g.summary_zh_source ?? null, nexus_summary: g.nexus_summary });
    return g;
  };

  const translate = async (force: boolean) => {
    setTranslating(true);
    try {
      const r = await api.translateSuiteSummaries({ suite_keys: [guide.suite_key], engine: "auto", force });
      const g = await reloadSummary();
      bump();
      if (r.translated_count > 0) toast.success("已译为中文简介", `引擎：${engineLabel(r.engine_used)}`);
      else if (r.failed > 0) toast.error("翻译失败", r.errors[0] ?? "翻译引擎未返回结果");
      else if (g.summary_zh) toast.info("该模组已有中文简介", "如需覆盖请点「重新翻译」");
      else toast.info("没有可翻译的英文简介");
    } catch (e) {
      toast.error("翻译简介失败", e);
    } finally {
      setTranslating(false);
    }
  };

  const startEdit = () => {
    setDraft(zh ?? "");
    setEditing(true);
  };

  const save = async () => {
    setSaving(true);
    try {
      const text = draft.trim();
      const r = await api.saveSuiteSummaryZh({ suite_key: guide.suite_key, summary_zh: text });
      onChange({ summary_zh: text || null, summary_zh_source: text ? "user" : null });
      setEditing(false);
      bump();
      toast.success(text ? "中文简介已保存" : "已清空中文简介", r.message ?? undefined);
    } catch (e) {
      toast.error("保存中文简介失败", e);
    } finally {
      setSaving(false);
    }
  };

  const editor = (
    <div className="space-y-2" data-testid="summary-editor">
      <Textarea
        autoFocus
        value={draft}
        maxLength={SUMMARY_MAX}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
        if ((e.ctrlKey || e.metaKey) && e.key === "s") {
        e.preventDefault();
        void save();
        } else if (e.key === "Escape") {
        e.stopPropagation();
        setEditing(false);
        }
        }}
        rows={3}
        placeholder="用一两句大白话说明这个模组是干什么的，例如：把机器摆在箱子旁边即可自动供料收货"
        className="h-auto min-h-[72px] resize-y py-2 text-footnote leading-relaxed"
        aria-label="编辑中文简介"
      />
      <div className="flex items-center gap-2">
        <span className="num text-caption text-ink-4">
          {draft.length} / {SUMMARY_MAX} · Ctrl+S 保存 · 留空即清除
        </span>
        <Button size="xs" variant="ghost" className="ml-auto" onClick={() => setEditing(false)}>
          取消
        </Button>
        <Button size="xs" variant="primary" icon={<Save className="size-3" />} loading={saving} onClick={save}>
          保存简介
        </Button>
      </div>
    </div>
  );

  return (
    <Section
      icon={<BookOpen className="size-3.5" />}
      title="功能简介"
      extra={
        <span className="num">
          {guide.author} · v{guide.installed_version}
        </span>
      }
      extraTitle={`${guide.author} · v${guide.installed_version}`}
    >
      <div data-testid="summary-card">
        {editing ? (
          editor
        ) : zh ? (
          <div className="rounded-sm bg-fill px-3 py-2.5">
            <p className="text-callout leading-relaxed text-ink select-text" data-testid="summary-zh-text">
              {zh}
            </p>
            <div className="mt-2 flex flex-wrap items-center gap-1.5">
              <SummarySourcePill source={guide.summary_zh_source ?? "translated"} />
              <span className="flex-1" />
              <Button size="xs" variant="ghost" icon={<PencilLine className="size-3" />} onClick={startEdit}>
                编辑
              </Button>
              {(nexus || manifest) && (
                <Button size="xs" variant="ghost" icon={<RotateCcw className="size-3" />} loading={translating} onClick={() => translate(true)}>
                  重新翻译
                </Button>
              )}
            </div>
          </div>
        ) : (
          <div className="space-y-2.5">
            {nexus || manifest ? (
              <p className="text-footnote leading-relaxed text-ink-2 select-text" lang="en">
                {nexus ?? manifest}
                <span className="ml-1.5 text-caption text-ink-4">— {nexus ? "Nexus 简介" : "manifest.json"}</span>
              </p>
            ) : (
              <p className="text-caption text-ink-3">作者没有提供任何描述</p>
            )}
            {nexus && manifest && manifest !== nexus && (
              <blockquote className="border-l-2 border-sep-strong pl-2.5 text-caption leading-relaxed text-ink-3 italic select-text" lang="en">
                {manifest}
                <span className="ml-1.5 text-caption text-ink-4 not-italic">— manifest.json</span>
              </blockquote>
            )}
            <div className="flex flex-wrap items-center gap-2 rounded-sm border border-dashed border-sep-strong bg-canvas px-3 py-2">
              <span className="min-w-0 flex-1 text-caption text-ink-3">还没有中文简介 · 一键机翻后，库列表每行都会显示这句中文说明</span>
              {!nexus && nexusModId && (
                <Button size="xs" variant="secondary" icon={<CloudDownload className="size-3" />} loading={fetching} onClick={onFetch}>
                  拉取 Nexus 简介
                </Button>
              )}
              {(nexus || manifest) && (
                <Button size="xs" variant="tinted" icon={<Languages className="size-3" />} loading={translating} onClick={() => translate(false)}>
                  一键译为中文
                </Button>
              )}
              <Button size="xs" variant="ghost" icon={<PencilLine className="size-3" />} onClick={startEdit}>
                手动填写
              </Button>
            </div>
          </div>
        )}

        {zh && originals.length > 0 && !editing && (
          <div className="mt-2">
            <button
              type="button"
              aria-expanded={enOpen}
              onClick={() => setEnOpen((v) => !v)}
              className="inline-flex items-center gap-1 text-caption font-medium text-ink-3 hover:text-accent-ink"
            >
              {enOpen ? <ChevronDown className="size-3.5" /> : <ChevronRight className="size-3.5" />}
              查看英文原文
            </button>
            {enOpen && (
              <div className="mt-1.5 space-y-2 animate-fade-in">
                {originals.map((o) => (
                  <blockquote key={o.label} className="border-l-2 border-sep-strong pl-2.5 text-caption leading-relaxed text-ink-2 select-text" lang="en">
                    {o.text}
                    <span className="ml-1.5 text-caption text-ink-4">— {o.label}</span>
                  </blockquote>
                ))}
              </div>
            )}
          </div>
        )}
      </div>
    </Section>
  );
}
