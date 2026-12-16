import { useEffect, useMemo, useRef, useState } from "react";
import {
  Bot,
  Check,
  ChevronDown,
  ChevronRight,
  Info,
  PieChart,
  Download,
  ExternalLink,
  FileJson,
  Link2,
  Plus,
  Sparkles,
  Trash2,
  Upload,
  Wand2,
} from "lucide-react";
import type {
  BatchDiscoverResponse,
  I18nDiffResponse,
  I18nEntryDiff,
  LocalizationOverviewGroup,
  LocalizationOverviewResponse,
  ModSuite,
  TranslateI18nRequest,
  TranslateI18nResponse,
} from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync, useDebounced } from "../lib/hooks";
import { cx, formatBeijing, formatPct } from "../lib/format";
import { DUAL_TRACK, ENGINE, LOCALIZATION, TRANSLATE_MODE, TRANSLATION_KIND } from "../lib/labels";
import { Modal, ModalIcon, useConfirm, useToast } from "../components/overlays";
import { ModAvatar } from "../components/ModAvatar";
import { PairingModal, type PairingDraft } from "../components/PairingModal";
import { Badge, Button, EmptyState, ErrorState, Field, IconButton, Input, LoadingBlock, ProgressBar, SearchBox, Segmented, Select, SourcePill, Textarea, VersionJump, ViewHeader } from "../components/ui";

type Tab = "overview" | "pairings" | "i18n";

export default function WorkshopPage() {
  const { overview } = useApp();
  const [tab, setTab] = useState<Tab>("overview");
  const [suiteKey, setSuiteKey] = useState<string | null>(null);
  useIntent("workshop", (i) => {
    if (i.tab === "overview" || i.tab === "pairings" || i.tab === "i18n") setTab(i.tab);
    if (i.suiteKey) {
      setTab("i18n");
      setSuiteKey(i.suiteKey);
    }
  });
  return (
    <>
      <ViewHeader title="汉化中心" description="告诉软件每个汉化是从哪下载的，以后模组更新时就能自动带上对应汉化；缺的中文也能在这里补翻">
        <Segmented
          value={tab}
          onChange={setTab}
          items={[
            { value: "overview", label: "总览", icon: <PieChart className="size-3.5" /> },
            { value: "pairings", label: "汉化来源", icon: <Link2 className="size-3.5" />, count: overview?.counts.paired_translations },
            { value: "i18n", label: "补翻缺的中文", icon: <FileJson className="size-3.5" /> },
          ]}
        />
      </ViewHeader>
      {tab === "overview" ? (
        <OverviewTab
          onTranslate={(k) => {
            setSuiteKey(k);
            setTab("i18n");
          }}
        />
      ) : tab === "pairings" ? (
        <PairingsTab />
      ) : (
        <I18nTab suiteKey={suiteKey} setSuiteKey={setSuiteKey} />
      )}
    </>
  );
}

// ─────────────────────────── V1.5 F4 汉化总览 ───────────────────────────

/** 8 类分成 4 段给分布条用：有中文 / 来源待登记 / 没有文字 / 还缺中文 */
const SEGMENT: Record<string, "zh" | "todo" | "none" | "missing"> = {
  builtin_i18n: "zh",
  native_cn: "zh",
  overlay_paired: "zh",
  standalone_translation_mod: "zh",
  direct_content_cn: "zh",
  overlay_unpaired: "todo",
  no_text: "none",
  untranslated_with_text: "missing",
};
const SEGMENT_STYLE = {
  zh: { label: "有中文", cls: "bg-accent" },
  todo: { label: "汉化来源待登记", cls: "bg-warning" },
  none: { label: "没有文字", cls: "bg-ink-4" },
  missing: { label: "还缺中文", cls: "bg-danger" },
} as const;

function OverviewTab({ onTranslate }: { onTranslate: (suiteKey: string) => void }) {
  const { version, bump } = useApp();
  const toast = useToast();
  const data = useAsync<LocalizationOverviewResponse>(() => api.getLocalizationOverview(), [version]);
  const suites = useAsync(() => api.listSuites({ sort: "name" }), [version]);
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [batch, setBatch] = useState<BatchDiscoverResponse | null>(null);
  const [draft, setDraft] = useState<PairingDraft | null>(null);
  const [discovering, setDiscovering] = useState(false);
  const discover = async () => {
    setDiscovering(true);
    try {
      setBatch(await api.discoverPairingsBatch({ suite_keys: null, only_unpaired_overlay: true, limit: 60 }));
    } catch (e) {
      toast.error("没能自动识别", e);
    } finally {
      setDiscovering(false);
    }
  };
  const toggle = (k: string) =>
    setOpen((p) => {
      const n = new Set(p);
      if (n.has(k)) n.delete(k);
      else n.add(k);
      return n;
    });

  if (data.error && !data.data) return <ErrorState error={data.error} onRetry={data.reload} />;
  if (!data.data) return <LoadingBlock rows={8} />;
  const d = data.data;
  const seg = { zh: 0, todo: 0, none: 0, missing: 0 };
  for (const g of d.groups) seg[SEGMENT[g.kind] ?? "none"] += g.count;
  const total = Math.max(1, d.total_suites);
  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8" data-testid="l10n-overview">
      <section className="card mb-4 px-5 py-4">
        <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <h2 className="text-title3 font-semibold text-ink">
            一共 <span className="num">{d.total_suites}</span> 个模组的中文情况
          </h2>
          <span className="text-footnote text-ink-3">
            {d.excluded_builtin_count > 0 && <>不算管家内置和 SMAPI 自带的 <span className="num">{d.excluded_builtin_count}</span> 个 · </>}
            已登记汉化来源 <span className="num">{d.total_pairings}</span> 条
          </span>
        </div>
        <div className="mt-3 flex h-2 overflow-hidden rounded-full bg-fill-3" aria-hidden>
          {(Object.keys(SEGMENT_STYLE) as (keyof typeof SEGMENT_STYLE)[]).map((k) =>
            seg[k] ? <span key={k} className={SEGMENT_STYLE[k].cls} style={{ width: `${(seg[k] / total) * 100}%` }} /> : null,
          )}
        </div>
        <ul className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-caption text-ink-2">
          {(Object.keys(SEGMENT_STYLE) as (keyof typeof SEGMENT_STYLE)[]).map((k) => (
            <li key={k} className="flex items-center gap-1.5">
              <span className={cx("size-2 rounded-full", SEGMENT_STYLE[k].cls)} />
              {SEGMENT_STYLE[k].label} <span className="num font-medium text-ink">{seg[k]}</span>
            </li>
          ))}
        </ul>
        <p className="mt-3 flex items-start gap-1.5 text-footnote text-ink" data-testid="l10n-hint">
          <Info className="mt-0.5 size-3.5 shrink-0 text-accent-ink" />
          <span className="min-w-0">
            <b className="font-medium">只有装了外部汉化的模组需要登记汉化来源</b>
            <span className="text-ink-2">（就是下面第 3、4 类）。登记以后，模组更新时管家能提醒你把汉化一起装上。</span>
          </span>
        </p>
      </section>
      <div className="space-y-2.5">
        {d.groups.map((g) => (
          <OverviewGroup
            key={g.kind}
            g={g}
            open={open.has(g.kind)}
            onToggle={() => toggle(g.kind)}
            action={
              g.kind === "overlay_unpaired" && g.count > 0 ? (
                <Button size="sm" variant="primary" icon={<Sparkles className="size-3.5" />} loading={discovering} onClick={discover} data-testid="l10n-discover">
                  自动识别汉化来源
                </Button>
              ) : null
            }
            renderItemAction={(it) =>
              g.kind === "untranslated_with_text" ? (
                it.has_i18n_default ? (
                  <Button size="xs" variant="tinted" icon={<Wand2 className="size-3" />} onClick={() => onTranslate(it.suite_key)} data-testid="l10n-translate">
                    去补翻
                  </Button>
                ) : (
                  <span className="shrink-0 text-caption text-ink-3" title={NO_I18N_HINT}>
                    暂时补不了
                  </span>
                )
              ) : g.kind === "overlay_unpaired" ? (
                <Button size="xs" variant="ghost" icon={<Plus className="size-3" />} onClick={() => setDraft({ suite_key: it.suite_key, suite_name: it.display_name })}>
                  手动登记
                </Button>
              ) : null
            }
          />
        ))}
      </div>
      <PairingModal draft={draft} suites={suites.data?.items} onClose={() => setDraft(null)} onSaved={bump} />
      <BatchDiscoverModal result={batch} onClose={() => setBatch(null)} onBind={(x) => setDraft(x)} onChanged={bump} />
    </div>
  );
}

const NO_I18N_HINT = "这个模组的文字直接写在内容文件里，没有单独的词典文件（i18n）。管家的补翻只能翻词典文件，这种要走另一种方式（比如找现成的汉化包），暂时补不了。";

function OverviewGroup({
  g,
  open,
  onToggle,
  action,
  renderItemAction,
}: {
  g: LocalizationOverviewGroup;
  open: boolean;
  onToggle: () => void;
  action: React.ReactNode;
  renderItemAction: (it: LocalizationOverviewGroup["items"][number]) => React.ReactNode;
}) {
  const { openSuite } = useApp();
  const tone = SEGMENT[g.kind] ?? "none";
  return (
    <section className="card overflow-hidden" data-l10n-group={g.kind}>
      <div className="flex items-center gap-3 px-4 py-3">
        <button type="button" onClick={onToggle} aria-expanded={open} disabled={g.count === 0} className="flex min-w-0 flex-1 items-center gap-3 text-left disabled:cursor-default">
          <span className={cx("num grid size-7 shrink-0 place-items-center rounded-full text-caption font-semibold text-on-accent", SEGMENT_STYLE[tone].cls)}>{g.order}</span>
          <span className="min-w-0 flex-1">
            <span className="block truncate text-callout font-medium text-ink" title={g.title_zh}>
              {g.title_zh}
            </span>
            <span className="block text-caption leading-snug text-ink-3">{g.description_zh}</span>
          </span>
          <span className="num shrink-0 text-title3 font-semibold text-ink">{g.count}</span>
          {g.count > 0 ? (
            open ? <ChevronDown className="size-4 shrink-0 text-ink-3" /> : <ChevronRight className="size-4 shrink-0 text-ink-3" />
          ) : (
            <span className="size-4 shrink-0" />
          )}
        </button>
        {action}
      </div>
      {open && g.kind === "untranslated_with_text" && g.items.some((x) => !x.has_i18n_default) && (
        <p className="flex items-start gap-1.5 border-t border-sep bg-fill px-4 py-2 text-caption text-ink-2" data-testid="l10n-no-i18n-note">
          <Info className="mt-px size-3.5 shrink-0 text-ink-3" />
          <span className="min-w-0">标着「暂时补不了」的，{NO_I18N_HINT.replace(/^这个模组的/, "")}</span>
        </p>
      )}
      {open && g.items.length > 0 && (
        <ul className="scroll-thin max-h-[360px] overflow-y-auto border-t border-sep">
          {g.items.map((it) => (
            <li key={it.suite_key} className="relative flex items-center gap-3 px-4 py-2 after:absolute after:right-4 after:bottom-0 after:left-14 after:h-px after:bg-sep last:after:hidden">
              <span className="w-7 shrink-0" />
              <span className="min-w-0 flex-1">
                <button type="button" className="block max-w-full truncate text-left text-footnote font-medium text-ink hover:text-accent-ink hover:underline" title={it.display_name} onClick={() => openSuite(it.suite_key, "pairing")}>
                  {it.display_name}
                </button>
                <span className="block truncate text-caption text-ink-3" title={it.note_zh}>
                  {it.category.replace(/^\[\d+\]\s*/, "")} · {it.note_zh}
                </span>
              </span>
              {renderItemAction(it)}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

// ─────────────────────────── 配对管理 ───────────────────────────

function PairingsTab() {
  const { version, bump, overview, openSuite } = useApp();
  const toast = useToast();
  const confirm = useConfirm();
  const pairings = useAsync(() => api.listPairings(), [version]);
  const suites = useAsync(() => api.listSuites({ sort: "name" }), [version]);
  const [draft, setDraft] = useState<PairingDraft | null>(null);
  const [batch, setBatch] = useState<BatchDiscoverResponse | null>(null);
  const [discovering, setDiscovering] = useState(false);
  const [exportJson, setExportJson] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const fileRef = useRef<HTMLInputElement>(null);
  const suiteMap = useMemo(() => new Map((suites.data?.items ?? []).map((s) => [s.suite_key, s])), [suites.data]);

  const rows = (pairings.data ?? []).filter((p) => {
    const q = search.trim().toLowerCase();
    if (!q) return true;
    const s = suiteMap.get(p.suite_key);
    return p.translation_name.toLowerCase().includes(q) || (s?.display_name.toLowerCase().includes(q) ?? false) || p.source_id.includes(q);
  });

  const discover = async () => {
    setDiscovering(true);
    try {
      const r = await api.discoverPairingsBatch({ suite_keys: null, only_unpaired_overlay: true, limit: 60 });
      setBatch(r);
    } catch (e) {
      toast.error("批量发现失败", e);
    } finally {
      setDiscovering(false);
    }
  };

  const remove = async (id: number, name: string) => {
    const ok = await confirm({ title: "删除汉化配对？", message: `将解除「${name}」的配对（不会删除任何文件）。`, tone: "danger", confirmText: "删除" });
    if (!ok) return;
    try {
      await api.deletePairing({ pairing_id: id });
      toast.success("已删除配对");
      bump();
    } catch (e) {
      toast.error("删除失败", e);
    }
  };

  const doExport = async () => {
    try {
      setExportJson(await api.exportPairings());
    } catch (e) {
      toast.error("导出失败", e);
    }
  };

  const doImport = async (file: File) => {
    try {
      const text = await file.text();
      const r = await api.importPairings({ json_content: text });
      toast.success("导入配对库完成", `新增 ${r.imported} 条，更新 ${r.updated} 条`);
      bump();
    } catch (e) {
      toast.error("导入失败", e);
    }
  };

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <Button variant="primary" icon={<Sparkles className="size-4" />} loading={discovering} onClick={discover}>
          自动识别汉化来源 <span className="num opacity-80">{overview?.counts.overlay_unpaired}</span>
        </Button>
        <Button variant="secondary" icon={<Plus className="size-4" />} onClick={() => setDraft({ suite_key: "" })}>
          手动添加
        </Button>
        <div className="mx-1 h-6 w-px bg-sep" />
        <Button size="sm" variant="ghost" icon={<Upload className="size-3.5" />} onClick={() => fileRef.current?.click()}>
          导入 JSON
        </Button>
        <Button size="sm" variant="ghost" icon={<Download className="size-3.5" />} onClick={doExport}>
          导出 JSON
        </Button>
        <input
          ref={fileRef}
          type="file"
          accept=".json,application/json"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) void doImport(f);
            e.target.value = "";
          }}
        />
        <span className="flex-1" />
        <SearchBox value={search} onChange={setSearch} placeholder="搜模组或汉化名称" className="w-[260px]" />
      </div>

      {pairings.error && !pairings.data ? (
        <ErrorState error={pairings.error} onRetry={pairings.reload} />
      ) : !pairings.data ? (
        <LoadingBlock rows={6} />
      ) : rows.length === 0 ? (
        <EmptyState icon={<Link2 className="size-5" />} title="还没有汉化配对" description="点击「批量发现」自动从 Nexus 检索中文汉化" />
      ) : (
        <div className="card overflow-hidden">
          {/* 定宽：版本 / 状态 / 操作三列给固定宽度，「汉化」占 25%，其余都给「模组」；单元格都 min-w-0 + 单行省略 */}
          <table className="w-full table-fixed text-footnote">
            <colgroup>
              <col />
              <col className="w-[25%]" />
              <col className="w-[184px]" />
              <col className="w-[136px]" />
              <col className="w-[80px]" />
            </colgroup>
            <thead className="text-left text-caption text-ink-3 shadow-hairline">
              <tr>
                <th className="truncate px-5 py-2.5 font-medium">模组</th>
                <th className="truncate px-2 py-2.5 font-medium">汉化</th>
                <th className="truncate px-2 py-2.5 font-medium">版本（已装 → 最新）</th>
                <th className="truncate px-2 py-2.5 font-medium">状态 / 更新于</th>
                <th className="px-2 py-2.5">
                  <span className="sr-only">操作</span>
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-sep">
              {rows.map((p) => {
                const s = suiteMap.get(p.suite_key);
                const dual = s ? DUAL_TRACK[s.dual_track_status] : null;
                const name = s?.display_name ?? p.suite_key;
                const base = `本体 ${s?.installed_version ?? "—"}${s?.latest_version && s.latest_version !== s.installed_version ? ` → ${s.latest_version}` : ""}`;
                const ver = p.latest_version && p.latest_version !== p.installed_version ? `${p.installed_version ?? "?"} → ${p.latest_version}` : (p.installed_version ?? "?");
                return (
                  <tr key={p.id} className="transition-colors hover:bg-fill">
                    <td className="min-w-0 px-5 py-3">
                      <button type="button" className="flex w-full min-w-0 items-center gap-2.5 text-left" onClick={() => openSuite(p.suite_key)} title={name}>
                        {s && <ModAvatar suite={s} size="md" />}
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-callout font-medium text-ink hover:underline" title={name}>{name}</span>
                          <span className="num block truncate text-caption text-ink-3" title={base}>
                            {base}
                          </span>
                        </span>
                      </button>
                    </td>
                    <td className="min-w-0 px-2 py-2.5">
                      <p className="truncate text-callout text-ink" title={p.translation_name}>
                        {p.translation_name}
                      </p>
                      <p className="mt-0.5 flex min-w-0 items-center gap-1 text-caption text-ink-3">
                        <SourcePill source={p.source_type} />
                        <span className="truncate">{TRANSLATION_KIND[p.translation_kind]}</span>
                        {p.verified_by_user && <Check className="size-3 shrink-0 text-accent-ink" />}
                      </p>
                    </td>
                    <td className="min-w-0 px-2 py-2.5" title={ver}>
                      <VersionJump className="max-w-full" from={p.installed_version} to={p.latest_version} />
                    </td>
                    <td className="min-w-0 px-2 py-2.5">
                      {dual && (
                        <Badge size="xs" tone={dual.tone} plain={dual.tone === "neutral"} title={dual.hint}>
                          {dual.label}
                        </Badge>
                      )}
                      <p className="num mt-0.5 truncate text-caption text-ink-4">{formatBeijing(p.updated_at).slice(0, 16)}</p>
                    </td>
                    <td className="px-2 py-2.5 text-right whitespace-nowrap">
                      <IconButton size="sm" label="打开汉化页面" onClick={() => openExternalUrl(p.translation_url)}>
                        <ExternalLink className="size-3.5" />
                      </IconButton>
                      <IconButton size="sm" label="删除配对" onClick={() => remove(p.id, p.translation_name)}>
                        <Trash2 className="size-3.5" />
                      </IconButton>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      <PairingModal draft={draft} suites={suites.data?.items} onClose={() => setDraft(null)} onSaved={bump} />
      <BatchDiscoverModal result={batch} onClose={() => setBatch(null)} onBind={(d) => setDraft(d)} onChanged={bump} />
      {exportJson !== null && (
        <Modal
          open
          onClose={() => setExportJson(null)}
          width="max-w-2xl"
          icon={
            <ModalIcon>
              <FileJson className="size-4" />
            </ModalIcon>
          }
          title="导出汉化配对库"
          footer={
            <>
              <Button
                variant="secondary"
                onClick={() => {
                  void navigator.clipboard?.writeText(exportJson).then(() => toast.success("已复制到剪贴板"));
                }}
              >
                复制
              </Button>
              <Button
                variant="primary"
                icon={<Download className="size-4" />}
                onClick={() => {
                  const url = URL.createObjectURL(new Blob([exportJson], { type: "application/json" }));
                  const a = document.createElement("a");
                  a.href = url;
                  a.download = "sdv-pairings.json";
                  a.click();
                  URL.revokeObjectURL(url);
                }}
              >
                保存 .json
              </Button>
            </>
          }
        >
          <textarea readOnly value={exportJson} className="num h-[360px] w-full resize-none rounded-sm p-3 text-caption select-text bg-fill" />
        </Modal>
      )}
    </div>
  );
}

function BatchDiscoverModal({
  result,
  onClose,
  onBind,
  onChanged,
}: {
  result: BatchDiscoverResponse | null;
  onClose: () => void;
  onBind: (d: PairingDraft) => void;
  onChanged: () => void;
}) {
  const toast = useToast();
  const [bound, setBound] = useState<Set<string>>(new Set());
  const [bulk, setBulk] = useState(false);
  if (!result) return null;
  const hits = result.items.filter((i) => i.top_candidate);
  const high = hits.filter((i) => (i.top_candidate?.confidence ?? 0) >= 0.85 && !bound.has(i.suite_key));

  const bindAllHigh = async () => {
    setBulk(true);
    let n = 0;
    for (const i of high) {
      const c = i.top_candidate!;
      try {
        await api.savePairing({
          suite_key: i.suite_key,
          translation_kind: c.translation_kind,
          source_type: c.source_type,
          source_id: c.source_id,
          translation_name: c.name,
          translation_url: c.url,
          installed_version: c.version,
          notes: `批量发现：${c.match_reason}`,
        });
        n++;
        setBound((b) => new Set(b).add(i.suite_key));
      } catch (e) {
        toast.error(`绑定「${i.display_name}」失败`, e);
      }
    }
    setBulk(false);
    toast.success(`已绑定 ${n} 个高置信度汉化`);
    onChanged();
  };

  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-3xl"
      icon={
        <ModalIcon tone="warning">
          <Sparkles className="size-4" />
        </ModalIcon>
      }
      title={`批量发现结果：${result.discovered} / ${result.processed} 命中`}
      subtitle="已校验中文正则（chinese|汉化|中文|简中|繁中|zh|cn），排除其他语言翻译包"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            关闭
          </Button>
          <Button variant="primary" loading={bulk} disabled={high.length === 0} onClick={bindAllHigh}>
            一键绑定把握大的（≥85%）{high.length}
          </Button>
        </>
      }
    >
      <ul className="space-y-1.5">
        {result.items.map((i) => {
          const c = i.top_candidate;
          return (
            <li key={i.suite_key} className="flex items-center gap-3 rounded-sm px-3 py-2 bg-fill">
              <div className="min-w-0 flex-1">
                <p className="truncate text-footnote font-semibold text-ink" title={i.display_name}>{i.display_name}</p>
                {c ? (
                  <p className="truncate text-caption text-ink-3">
                    → {c.name} · {c.author} · 👍 {c.endorsements} · 共 {i.candidates_count} 个候选
                  </p>
                ) : (
                  <p className="text-caption text-ink-4">未找到中文汉化候选</p>
                )}
              </div>
              {c && <span className={cx("num text-caption font-semibold", c.confidence >= 0.85 ? "text-accent-ink" : "text-warning")}>{Math.round(c.confidence * 100)}%</span>}
              {c &&
                (bound.has(i.suite_key) ? (
                  <Badge size="xs" tone="accent">
                    已绑定
                  </Badge>
                ) : (
                  <Button size="xs" variant="tinted" onClick={() => onBind({ suite_key: i.suite_key, suite_name: i.display_name, candidate: c })}>
                    审核绑定
                  </Button>
                ))}
            </li>
          );
        })}
      </ul>
    </Modal>
  );
}

// ─────────────────────────── i18n 词条对比与补翻 ───────────────────────────

type EntryFilter = "missing" | "changed_en" | "translated" | "all";

function I18nTab({ suiteKey, setSuiteKey }: { suiteKey: string | null; setSuiteKey: (k: string) => void }) {
  const { version } = useApp();
  const suites = useAsync(() => api.listSuites({ sort: "name" }), [version]);
  const [onlyMissing, setOnlyMissing] = useState(true);
  const [q, setQ] = useState("");
  const list = useMemo(() => {
    const xs = (suites.data?.items ?? []).filter((s) => s.components.some((c) => c.has_i18n_default));
    const f = xs.filter((s) => (!onlyMissing || s.missing_zh_keys + s.changed_en_keys > 0) && (!q || s.display_name.toLowerCase().includes(q.toLowerCase())));
    return f.sort((a, b) => b.missing_zh_keys + b.changed_en_keys - (a.missing_zh_keys + a.changed_en_keys));
  }, [suites.data, onlyMissing, q]);

  useEffect(() => {
    if (!suiteKey && list.length) setSuiteKey(list[0].suite_key);
  }, [suiteKey, list, setSuiteKey]);

  return (
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-[270px] shrink-0 flex-col border-r border-sep bg-surface/60">
        <div className="space-y-2 border-b border-sep p-3">
          <SearchBox value={q} onChange={setQ} placeholder="筛选含 i18n 的模组" />
          <Segmented
            size="sm"
            value={onlyMissing ? "missing" : "all"}
            onChange={(v) => setOnlyMissing(v === "missing")}
            items={[
              { value: "missing", label: "缺中文 / 低覆盖" },
              { value: "all", label: "全部 i18n" },
            ]}
          />
        </div>
        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto p-1.5">
          {!suites.data ? (
            <LoadingBlock rows={6} />
          ) : list.length === 0 ? (
            <EmptyState title="全部汉化完整 🎉" />
          ) : (
            list.map((s) => <SuitePick key={s.suite_key} s={s} active={s.suite_key === suiteKey} onClick={() => setSuiteKey(s.suite_key)} />)
          )}
        </div>
      </aside>
      <section className="flex min-w-0 flex-1 flex-col">
        {suiteKey ? <I18nEditor key={suiteKey} suiteKey={suiteKey} /> : <EmptyState title="选择左侧的模组查看词条对比" />}
      </section>
    </div>
  );
}

function SuitePick({ s, active, onClick }: { s: ModSuite; active: boolean; onClick: () => void }) {
  const loc = LOCALIZATION[s.localization_mode];
  const gap = s.missing_zh_keys + s.changed_en_keys;
  return (
    <button
      type="button"
      onClick={onClick}
      className={cx("flex w-full items-center gap-2 rounded-sm px-2 py-1.5 text-left transition-colors", active ? "bg-accent-soft" : "hover:bg-fill")}
    >
      <ModAvatar suite={s} size="sm" />
      <span className="min-w-0 flex-1">
        <span className={cx("block truncate text-footnote", active ? "font-medium text-accent-ink" : "text-ink")} title={s.display_name}>{s.display_name}</span>
        <span className="block truncate text-caption text-ink-3" title={loc.label}>{loc.label}</span>
      </span>
      {gap > 0 ? (
        <span className="num shrink-0 text-caption font-medium text-ink-3" title={`缺 ${s.missing_zh_keys} · 变更 ${s.changed_en_keys}`}>
          {gap}
        </span>
      ) : (
        <Check className="size-3.5 shrink-0 text-ink-4" />
      )}
    </button>
  );
}

function I18nEditor({ suiteKey }: { suiteKey: string }) {
  const { version, bump, gameRunning, openSuite } = useApp();
  const diff = useAsync<I18nDiffResponse>(() => api.getI18nDiff({ suite_key: suiteKey }), [suiteKey, version]);
  const [comp, setComp] = useState(0);
  const [filter, setFilter] = useState<EntryFilter>("missing");
  const [search, setSearch] = useState("");
  const [mtOpen, setMtOpen] = useState(false);
  const qd = useDebounced(search, 120);
  const d = diff.data;
  const c = d?.components[Math.min(comp, (d?.components.length ?? 1) - 1)];

  useEffect(() => {
    if (c && filter === "missing" && c.missing_keys === 0 && c.changed_en_keys > 0) setFilter("changed_en");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [c?.unique_id]);

  const entries = useMemo(() => {
    if (!c) return [];
    const q = qd.trim().toLowerCase();
    return c.entries.filter(
      (e) =>
        (filter === "all" || e.status === filter) &&
        (!q || e.key.toLowerCase().includes(q) || e.en_value.toLowerCase().includes(q) || (e.zh_value ?? "").toLowerCase().includes(q)),
    );
  }, [c, filter, qd]);

  if (diff.error && !d) return <ErrorState error={diff.error} onRetry={diff.reload} />;
  if (!d) return <LoadingBlock rows={8} />;
  if (d.components.length === 0) return <EmptyState icon={<FileJson className="size-5" />} title="该模组没有 i18n/default.json" />;

  return (
    <>
      <div className="shrink-0 border-b border-sep px-5 py-4">
        <div className="flex items-center gap-2">
          <button type="button" className="truncate text-body font-semibold text-ink hover:text-accent-ink" onClick={() => openSuite(suiteKey)}>
            {d.display_name}
          </button>
          <span className="flex-1" />
          <Button size="sm" variant="primary" icon={<Bot className="size-3.5" />} onClick={() => setMtOpen(true)}>
            机器翻译缺的中文
          </Button>
        </div>
        <div className="mt-2.5 grid gap-2" style={{ gridTemplateColumns: `repeat(${Math.min(d.components.length, 3)}, minmax(0, 1fr))` }}>
          {d.components.map((x, i) => (
            <button
              key={x.unique_id + x.rel_path}
              type="button"
              onClick={() => setComp(i)}
              className={cx("rounded-card px-3.5 py-2.5 text-left transition-colors", i === comp ? "bg-accent-soft ring-1 ring-accent" : "bg-fill hover:bg-fill-2")}
            >
              <div className="flex items-center gap-2">
                <span className="min-w-0 flex-1 truncate text-footnote font-semibold text-ink" title={x.component_name}>{x.component_name}</span>
                <span className={cx("num text-caption font-semibold", x.coverage_pct >= 99.9 ? "text-ink-2" : x.coverage_pct >= 80 ? "text-warning" : "text-danger")}>
                  {formatPct(x.coverage_pct, 1)}
                </span>
              </div>
              <ProgressBar className="mt-1.5" value={x.coverage_pct} tone={x.coverage_pct >= 99.9 ? "accent" : x.coverage_pct >= 80 ? "warning" : "danger"} />
              <p className="num mt-1 text-caption text-ink-3">
                {x.total_keys} 键 · 缺 {x.missing_keys} · 英文变更 {x.changed_en_keys} · 已译 {x.preserved_keys}
              </p>
            </button>
          ))}
        </div>
      </div>

      {c && (
        <>
          <div className="flex shrink-0 items-center gap-2 border-b border-sep px-4 py-2">
            <Segmented
              size="sm"
              className="shrink-0"
              value={filter}
              onChange={setFilter}
              items={[
                { value: "missing", label: "缺失", count: c.missing_keys },
                { value: "changed_en", label: "英文变更", count: c.changed_en_keys },
                { value: "translated", label: "已翻译", count: c.preserved_keys },
                { value: "all", label: "全部", count: c.total_keys },
              ]}
            />
            <span className="num min-w-0 flex-1 truncate text-caption text-ink-4" title={`${c.file} ⇄ ${c.zh_file}`}>
              {c.file} ⇄ {c.zh_file}
            </span>
            <SearchBox value={search} onChange={setSearch} placeholder="搜索键 / 英文 / 中文" className="w-[240px] min-w-[150px] shrink" />
          </div>
          <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
            {entries.length === 0 ? (
              <EmptyState title="没有匹配的词条" />
            ) : (
              <div className="divide-y divide-sep">
                {entries.map((e) => (
                  <EntryRow key={e.key} e={e} uniqueId={c.unique_id} file={c.zh_file} locked={gameRunning} onSaved={bump} />
                ))}
              </div>
            )}
          </div>
        </>
      )}
      <TranslatePanel open={mtOpen} onClose={() => setMtOpen(false)} suiteKey={suiteKey} name={d.display_name} onApplied={bump} />
    </>
  );
}

const ENTRY_TONE: Record<I18nEntryDiff["status"], { label: string; tone: "danger" | "warning" | "accent" }> = {
  missing: { label: "缺失", tone: "danger" },
  changed_en: { label: "英文变更", tone: "warning" },
  translated: { label: "已译", tone: "accent" },
};

function EntryRow({ e, uniqueId, file, locked, onSaved }: { e: I18nEntryDiff; uniqueId: string; file: string; locked: boolean; onSaved: () => void }) {
  const toast = useToast();
  const [value, setValue] = useState(e.zh_value ?? "");
  const [saving, setSaving] = useState(false);
  const dirty = value !== (e.zh_value ?? "");
  const save = async () => {
    if (!dirty) return;
    setSaving(true);
    try {
      await api.updateI18nEntry({ unique_id: uniqueId, file, key: e.key, value });
      toast.success("已写回 zh.json", e.key);
      onSaved();
    } catch (err) {
      toast.error("保存译文失败", err);
    } finally {
      setSaving(false);
    }
  };
  const st = ENTRY_TONE[e.status];
  return (
    <div className="row-cv grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] gap-3 px-4 py-2.5" style={{ containIntrinsicSize: "auto 76px" }}>
      <div className="min-w-0">
        <p className="flex items-center gap-1.5">
          <Badge size="xs" tone={st.tone}>
            {st.label}
          </Badge>
          <span className="num truncate text-caption text-ink-3 select-text" title={e.key}>{e.key}</span>
        </p>
        <p className="mt-1 text-footnote leading-relaxed break-words text-ink-2 select-text">{e.en_value}</p>
      </div>
      <div className="min-w-0">
        <Textarea
          rows={2}
          value={value}
          disabled={locked}
          placeholder="输入中文译文，保留 {{token}} / @ / $h 等控制符"
          onChange={(ev) => setValue(ev.target.value)}
          onKeyDown={(ev) => {
          if (ev.key === "Enter" && (ev.ctrlKey || ev.metaKey)) void save();
          }}
          className="h-auto min-h-[52px] resize-y py-1.5 text-footnote leading-relaxed select-text" modified={dirty}
        />
        {dirty && (
          <div className="mt-1 flex items-center justify-end gap-1.5">
            <span className="text-caption text-ink-4">Ctrl+Enter 保存</span>
            <Button size="xs" variant="ghost" onClick={() => setValue(e.zh_value ?? "")}>
              撤销
            </Button>
            <Button size="xs" variant="primary" loading={saving} onClick={save}>
              保存
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}

function TranslatePanel({ open, onClose, suiteKey, name, onApplied }: { open: boolean; onClose: () => void; suiteKey: string; name: string; onApplied: () => void }) {
  const toast = useToast();
  const [engine, setEngine] = useState<TranslateI18nRequest["engine"]>("auto");
  const [mode, setMode] = useState<TranslateI18nRequest["mode"]>("fill_missing");
  const [maxKeys, setMaxKeys] = useState(200);
  const [preview, setPreview] = useState<TranslateI18nResponse | null>(null);
  const [busy, setBusy] = useState<"dry" | "apply" | null>(null);
  if (!open) return null;
  const run = async (dry: boolean) => {
    setBusy(dry ? "dry" : "apply");
    try {
      const r = await api.translateI18n({ suite_keys: [suiteKey], engine, mode, dry_run: dry, max_keys: maxKeys });
      if (dry) setPreview(r);
      else {
        toast.success(`已写回 ${r.translated_count} 条机翻译文`, `引擎：${r.engine_used}（操作可撤销）`);
        setPreview(null);
        onApplied();
        onClose();
      }
    } catch (e) {
      toast.error(dry ? "预览失败" : "写回失败", e);
    } finally {
      setBusy(null);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-3xl"
      icon={
        <ModalIcon tone="accent">
          <Wand2 className="size-4" />
        </ModalIcon>
      }
      title="控制符保护增量机翻"
      subtitle={`${name} · 自动保护 {{token}} / @ / ^ / $h / # 等 SMAPI 控制符`}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="secondary" loading={busy === "dry"} onClick={() => run(true)}>
            先预览
          </Button>
          <Button variant="primary" loading={busy === "apply"} disabled={!preview || preview.translated_count === 0} onClick={() => run(false)}>
            写入 {preview ? preview.translated_count : ""}
          </Button>
        </>
      }
    >
      <div className="grid grid-cols-3 gap-3">
        <Field label="翻译引擎">
          <Select value={engine} onChange={(e) => setEngine(e.target.value as TranslateI18nRequest["engine"])}>
            {(Object.keys(ENGINE) as TranslateI18nRequest["engine"][]).map((k) => (
              <option key={k} value={k}>
                {ENGINE[k]}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="模式">
          <Select value={mode} onChange={(e) => setMode(e.target.value as TranslateI18nRequest["mode"])}>
            {(Object.keys(TRANSLATE_MODE) as TranslateI18nRequest["mode"][]).map((k) => (
              <option key={k} value={k}>
                {TRANSLATE_MODE[k]}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="最多翻译键数">
          <Input type="number" className="num" min={1} max={5000} value={maxKeys} onChange={(e) => setMaxKeys(Math.max(1, Number(e.target.value) || 1))} />
        </Field>
      </div>
      {preview && (
        <div className="mt-4">
          <p className="mb-2 text-caption text-ink-3">
            引擎 <b className="text-ink">{preview.engine_used}</b> · 预览 <b className="num text-ink">{preview.translated_count}</b> 条（尚未写入）
          </p>
          {preview.items.length === 0 ? (
            <EmptyState title="没有需要翻译的词条" />
          ) : (
            <ul className="scroll-thin max-h-[46vh] space-y-1.5 overflow-y-auto">
              {preview.items.map((it) => (
                <li key={it.unique_id + it.key} className="rounded-sm px-3 py-2 text-caption bg-fill">
                  <p className="num text-caption text-ink-4">{it.key}</p>
                  <p className="mt-0.5 text-ink-2">{it.en_value}</p>
                  {it.old_zh && <p className="mt-0.5 text-danger line-through decoration-danger/50">{it.old_zh}</p>}
                  <p className="mt-0.5 font-medium text-accent-ink">{it.new_zh}</p>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </Modal>
  );
}
