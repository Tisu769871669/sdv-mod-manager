import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowDownUp,
  Boxes,
  CheckSquare,
  ChevronRight,
  CircleAlert,
  CloudDownload,
  FolderInput,
  FolderOpen,
  FolderPlus,
  BookText,
  Images,
  Languages,
  Layers,
  PanelRightOpen,
  Power,
  PowerOff,
  RefreshCw,
  Tag,
  Tags,
  Trash2,
  X,
} from "lucide-react";
import type { ModSuite, SuiteQuery, TagCount } from "../lib/ipc-types";
import { api, isTauriRuntime } from "../lib/tauri-bridge";
import { useApp, useIntent, type LibraryBucket } from "../lib/app-context";
import { useAsync, useDebounced } from "../lib/hooks";
import { cx, formatBytes, formatMs, formatNumber } from "../lib/format";
import { DUAL_TRACK, LOCALIZATION, PRIORITY } from "../lib/labels";
import { Modal, ModalIcon, Popover, useToast } from "../components/overlays";
import { useModActions } from "../components/DisableImpactModal";
import { avatarStore, ModAvatar } from "../components/ModAvatar";
import { SummaryLine, useSummaryBatch } from "../components/SummaryTools";
import {
  Badge,
  Button,
  Checkbox,
  Chip,
  EmptyState,
  ErrorState,
  Field,
  IconButton,
  LoadingBlock,
  SearchBox,
  Toggle,
  VersionJump,
} from "../components/ui";

type SortKey = NonNullable<SuiteQuery["sort"]>;

const SORTS: { value: SortKey; label: string }[] = [
  { value: "name", label: "名称" },
  { value: "priority", label: "梯队" },
  { value: "status", label: "启用状态" },
  { value: "category", label: "分类" },
  { value: "size", label: "磁盘体积" },
  { value: "load_time", label: "加载耗时" },
];

const BUCKETS: { id: LibraryBucket; label: string; icon: ReactNode }[] = [
  { id: "all", label: "全部 Mod", icon: <Boxes className="size-4" /> },
  { id: "enabled", label: "已启用", icon: <Power className="size-4 text-pine" /> },
  { id: "disabled", label: "已禁用", icon: <PowerOff className="size-4 text-ink-faint" /> },
  { id: "updatable", label: "有更新", icon: <CloudDownload className="size-4 text-mist" /> },
  { id: "issues", label: "存在问题 / 缺前置 / 报错", icon: <CircleAlert className="size-4 text-clay" /> },
  { id: "direct_cn", label: "高危直改汉化", icon: <AlertTriangle className="size-4 text-amber" /> },
];

export default function LibraryPage() {
  const { overview, version, logVersion, bump, openSuite, gameRunning } = useApp();
  const { toggle, uninstall, pending } = useModActions();
  const toast = useToast();
  const [bucket, setBucket] = useState<LibraryBucket>("all");
  const [category, setCategory] = useState<string | null>(null);
  const [tag, setTag] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<SortKey>("name");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [newCatOpen, setNewCatOpen] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const summaryBatch = useSummaryBatch();
  const searchRef = useRef<HTMLDivElement>(null);
  const q = useDebounced(search, 140);

  useIntent("library", (i) => {
    setBucket(i.bucket ?? "all");
    setCategory(i.category ?? null);
    setTag(i.tag ?? null);
    setSearch(i.search ?? "");
    setSelected(new Set());
  });

  const query: SuiteQuery = useMemo(
    () => ({
      search: q || null,
      category,
      tag,
      sort,
      enabled_filter: bucket === "enabled" ? "enabled" : bucket === "disabled" ? "disabled" : null,
      updatable_only: bucket === "updatable" || null,
      has_issues_only: bucket === "issues" || null,
      localization_mode: bucket === "direct_cn" ? "direct_content_cn" : null,
    }),
    [q, category, tag, sort, bucket],
  );

  const list = useAsync(() => api.listSuites(query), [query, version, logVersion]);
  const tags = useAsync<TagCount[]>(() => api.listAllTags(), [version]);
  const items = list.data?.items ?? [];

  // 选择集只保留当前列表中存在的项
  useEffect(() => {
    if (!list.data) return;
    const keys = new Set(list.data.items.map((s) => s.suite_key));
    setSelected((sel) => {
      const n = new Set([...sel].filter((k) => keys.has(k)));
      return n.size === sel.size ? sel : n;
    });
  }, [list.data]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.querySelector("input")?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const c = overview?.counts;
  const issuesTotal = overview?.categories.reduce((n, x) => n + x.issues, 0) ?? 0;
  const bucketCount: Record<LibraryBucket, number | undefined> = {
    all: c?.total_suites,
    enabled: c?.enabled_suites,
    disabled: c?.disabled_suites,
    updatable: c ? c.base_updatable + c.translation_only_update : undefined,
    issues: issuesTotal,
    direct_cn: c?.direct_cn_warning,
  };

  const selectedSuites = items.filter((s) => selected.has(s.suite_key));
  const allChecked = items.length > 0 && selected.size === items.length;

  const syncCovers = async () => {
    setSyncing(true);
    try {
      const r = await api.syncNexusThumbnails({ suite_keys: null, download_local_cache: true });
      avatarStore.invalidateAll();
      toast.success("Nexus 封面图同步完成", `新增 ${r.fetched_urls} 个封面链接，本地缓存 ${r.downloaded_files} 张${r.failed ? `，${r.failed} 个失败` : ""}`);
      bump();
    } catch (e) {
      toast.error("同步封面失败", e);
    } finally {
      setSyncing(false);
    }
  };

  const batchMove = async (target: string) => {
    let ok = 0;
    for (const s of selectedSuites) {
      try {
        await api.moveSuiteCategory({ suite_key: s.suite_key, target_category: target });
        ok++;
      } catch (e) {
        toast.error(`移动「${s.display_name}」失败`, e);
        break;
      }
    }
    if (ok) toast.success(`已移动 ${ok} 个 Mod 到 ${target}`);
    setSelected(new Set());
    bump();
  };

  const batchTag = async (t: string) => {
    for (const s of selectedSuites) {
      if (s.tags.includes(t)) continue;
      try {
        await api.setSuiteTags({ suite_key: s.suite_key, tags: [...s.tags, t] });
      } catch (e) {
        toast.error("打标签失败", e);
        return;
      }
    }
    toast.success(`已为 ${selectedSuites.length} 个 Mod 添加标签「${t}」`);
    bump();
  };

  const openExplorer = async (s: ModSuite) => {
    const rel = s.components[0]?.rel_path;
    if (!rel || !overview) return;
    try {
      const r = await api.openPathInExplorer({ path: `${overview.mods_dir}\\${rel.replace(/\//g, "\\")}` });
      if (!isTauriRuntime() && r.message) toast.info("资源管理器", r.message);
    } catch (e) {
      toast.error("打开失败", e);
    }
  };

  return (
    <div className="flex min-h-0 flex-1">
      {/* ── 左：分类侧栏 ── */}
      <aside className="scroll-thin flex w-[230px] shrink-0 flex-col overflow-y-auto border-r border-line bg-surface/60">
        <div className="space-y-0.5 p-2">
          {BUCKETS.map((b) => {
            const active = bucket === b.id && !category && !tag;
            return (
              <button
                key={b.id}
                type="button"
                onClick={() => {
                  setBucket(b.id);
                  setCategory(null);
                  setTag(null);
                }}
                className={cx(
                  "flex h-8 w-full items-center gap-2 rounded-lg px-2.5 text-left text-[12.5px] transition-colors",
                  active ? "bg-pine-soft font-semibold text-pine" : "text-ink-soft hover:bg-linen",
                )}
              >
                {b.icon}
                <span className="min-w-0 flex-1 truncate">{b.label}</span>
                <span className={cx("num text-[11px]", b.id === "issues" && (bucketCount.issues ?? 0) > 0 ? "font-semibold text-clay" : "text-ink-faint")}>
                  {bucketCount[b.id] ?? "—"}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center justify-between px-4 pt-2 pb-1">
          <span className="text-[11px] font-semibold tracking-wide text-ink-mute">中文分类目录</span>
          <button type="button" onClick={() => setNewCatOpen(true)} className="flex items-center gap-0.5 text-[11.5px] font-medium text-pine hover:underline">
            <FolderPlus className="size-3.5" /> 新建分类
          </button>
        </div>
        <div className="space-y-0.5 px-2 pb-2">
          {(overview?.categories ?? []).map((cat) => {
            const active = category === cat.name;
            const allOn = cat.total > 0 && cat.enabled === cat.total;
            return (
              <div
                key={cat.name}
                className={cx(
                  "group flex h-8 items-center gap-1.5 rounded-lg pr-1 pl-2.5 text-[12.5px] transition-colors",
                  active ? "bg-pine-soft text-pine" : "text-ink-soft hover:bg-linen",
                )}
              >
                <button
                  type="button"
                  className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
                  onClick={() => {
                    setCategory(active ? null : cat.name);
                    setBucket("all");
                    setTag(null);
                  }}
                  title={`${cat.name} · ${formatBytes(cat.disk_bytes)}`}
                >
                  <FolderOpen className={cx("size-3.5 shrink-0", active ? "text-pine" : "text-amber")} />
                  <span className={cx("min-w-0 flex-1 truncate", active && "font-semibold")}>{cat.name}</span>
                  {cat.issues > 0 && <span className="size-1.5 shrink-0 rounded-full bg-clay" title={`${cat.issues} 个问题`} />}
                  <span className="num shrink-0 text-[10.5px] text-ink-faint group-hover:hidden">
                    {cat.enabled}/{cat.total}
                  </span>
                </button>
                <span className="hidden shrink-0 items-center group-hover:flex">
                  <IconButton
                    size="sm"
                    label={`启用分类「${cat.name}」全部 Mod`}
                    disabled={gameRunning || cat.total === 0 || allOn}
                    onClick={() => toggle({ target_type: "category", targets: [cat.name], enable: true, label: cat.name })}
                    className="size-6"
                  >
                    <Power className="size-3.5 text-pine" />
                  </IconButton>
                  <IconButton
                    size="sm"
                    label={`禁用分类「${cat.name}」全部 Mod`}
                    disabled={gameRunning || cat.enabled === 0}
                    onClick={() => toggle({ target_type: "category", targets: [cat.name], enable: false, label: cat.name })}
                    className="size-6"
                  >
                    <PowerOff className="size-3.5 text-clay" />
                  </IconButton>
                </span>
              </div>
            );
          })}
        </div>

        {(tags.data?.length ?? 0) > 0 && (
          <>
            <div className="px-4 pt-2 pb-1.5 text-[11px] font-semibold tracking-wide text-ink-mute">自定义标签</div>
            <div className="flex flex-wrap gap-1.5 px-3 pb-4">
              {tags.data!.map((t) => (
                <button
                  key={t.tag}
                  type="button"
                  onClick={() => {
                    setTag(tag === t.tag ? null : t.tag);
                    setCategory(null);
                    setBucket("all");
                  }}
                  className={cx(
                    "inline-flex h-6 items-center gap-1 rounded-full border px-2 text-[11.5px] transition-colors",
                    tag === t.tag ? "border-pine bg-pine text-white" : "border-line bg-surface text-ink-soft hover:border-pine-line",
                  )}
                >
                  <Tag className="size-3" />
                  {t.tag}
                  <span className="num opacity-70">{t.count}</span>
                </button>
              ))}
            </div>
          </>
        )}
      </aside>

      {/* ── 右：高密度列表 ── */}
      <section className="flex min-w-0 flex-1 flex-col">
        <div className="flex shrink-0 items-center gap-2 border-b border-line bg-surface/70 px-4 py-2.5">
          <div ref={searchRef} className="w-[320px] min-w-[160px] flex-1 2xl:flex-none">
            <SearchBox value={search} onChange={setSearch} placeholder="搜名称、中文简介、N 网尾号（如 3753）、作者或标签...  (Ctrl+F)" />
          </div>
          <label className="flex items-center gap-1.5 text-[12px] text-ink-mute">
            <ArrowDownUp className="size-3.5" />
            <select className="field h-9 w-[118px]" value={sort} onChange={(e) => setSort(e.target.value as SortKey)}>
              {SORTS.map((s) => (
                <option key={s.value} value={s.value}>
                  按{s.label}
                </option>
              ))}
            </select>
          </label>
          {(category || tag || bucket !== "all") && (
            <button
              type="button"
              onClick={() => {
                setCategory(null);
                setTag(null);
                setBucket("all");
              }}
              className="flex h-7 items-center gap-1 rounded-full border border-pine-line bg-pine-soft px-2.5 text-[12px] text-pine"
            >
              {category ?? (tag ? `#${tag}` : BUCKETS.find((b) => b.id === bucket)?.label)}
              <X className="size-3" />
            </button>
          )}
          <div className="flex-1" />
          <span className="num shrink-0 text-[12px] whitespace-nowrap text-ink-mute">
            {list.data ? formatNumber(list.data.total) : "—"}
            <span className="hidden xl:inline"> 个 Suite</span>
          </span>
          <div className="flex shrink-0 items-center rounded-lg border border-line bg-surface p-0.5 shadow-card" role="group" aria-label="封面与简介维护">
            <Button size="xs" variant="ghost" icon={<Images className="size-3.5" />} loading={syncing} onClick={syncCovers} aria-label="同步 Nexus 封面图" title="通过 Nexus 批量获取封面并缓存到 ./data/">
              <span className="hidden xl:inline">同步封面</span>
              <span className="xl:hidden">封面</span>
            </Button>
            <span className="h-4 w-px bg-line" />
            <Button
              size="xs"
              variant="ghost"
              icon={<BookText className="size-3.5" />}
              loading={summaryBatch.syncing}
              onClick={summaryBatch.syncSummaries}
              aria-label="批量拉简介"
              title="批量拉取所有 Nexus Mod 的作者简介（顺带同步封面图），已缓存的自动跳过"
            >
              <span className="hidden xl:inline">批量拉简介</span>
              <span className="xl:hidden">拉简介</span>
            </Button>
            <span className="h-4 w-px bg-line" />
            <Button
              size="xs"
              variant="ghost"
              className="text-pine hover:text-pine"
              icon={<Languages className="size-3.5" />}
              onClick={summaryBatch.openTranslate}
              aria-label="批量汉化简介"
              title="把英文简介批量翻译成一句中文，列表每行即可显示中文功能说明"
            >
              <span className="hidden xl:inline">批量汉化简介</span>
              <span className="xl:hidden">汉化简介</span>
            </Button>
          </div>
          <IconButton label="刷新列表" onClick={list.reload}>
            <RefreshCw className={cx("size-4", list.loading && "animate-spin")} />
          </IconButton>
        </div>

        {selected.size > 0 && (
          <BatchBar
            count={selected.size}
            categories={(overview?.categories ?? []).map((x) => x.name)}
            disabled={gameRunning}
            onEnable={() =>
              toggle({ target_type: "suite", targets: [...selected], enable: true, label: `${selected.size} 个 Mod` }).then((ok) => ok && setSelected(new Set()))
            }
            onDisable={() =>
              toggle({ target_type: "suite", targets: [...selected], enable: false, label: `${selected.size} 个 Mod` }).then((ok) => ok && setSelected(new Set()))
            }
            onMove={batchMove}
            onTag={batchTag}
            onUninstall={() => uninstall(selectedSuites).then((ok) => ok && setSelected(new Set()))}
            onClear={() => setSelected(new Set())}
          />
        )}

        <div className="flex h-8 shrink-0 items-center gap-3 border-b border-line bg-canvas px-4 text-[11px] font-medium text-ink-mute">
          <Checkbox
            checked={allChecked}
            indeterminate={selected.size > 0 && !allChecked}
            onChange={(v) => setSelected(v ? new Set(items.map((s) => s.suite_key)) : new Set())}
          />
          <span className="w-9" />
          <span className="flex-1">Mod / 状态</span>
          <span className="hidden w-[150px] xl:block">体积 · 加载</span>
          <span className="w-[86px] text-right">启用</span>
          <span className="w-[60px]" />
        </div>

        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
          {list.error && !list.data ? (
            <ErrorState error={list.error} onRetry={list.reload} />
          ) : !list.data ? (
            <LoadingBlock rows={10} />
          ) : items.length === 0 ? (
            <EmptyState icon={<Layers className="size-5" />} title="没有匹配的 Mod" description="换个关键词或清除筛选条件试试" />
          ) : (
            items.map((s) => (
              <SuiteRow
                key={s.suite_key}
                suite={s}
                checked={selected.has(s.suite_key)}
                busy={pending.has(s.suite_key)}
                locked={gameRunning}
                onCheck={(v) =>
                  setSelected((sel) => {
                    const n = new Set(sel);
                    if (v) n.add(s.suite_key);
                    else n.delete(s.suite_key);
                    return n;
                  })
                }
                onToggle={(v) => toggle({ target_type: "suite", targets: [s.suite_key], enable: v, label: s.display_name })}
                onOpen={() => openSuite(s.suite_key)}
                onExplorer={() => openExplorer(s)}
              />
            ))
          )}
        </div>
      </section>

      <NewCategoryModal open={newCatOpen} onClose={() => setNewCatOpen(false)} onCreated={bump} />
      {summaryBatch.modal}
    </div>
  );
}

function SuiteRow({
  suite: s,
  checked,
  busy,
  locked,
  onCheck,
  onToggle,
  onOpen,
  onExplorer,
}: {
  suite: ModSuite;
  checked: boolean;
  busy: boolean;
  locked: boolean;
  onCheck: (v: boolean) => void;
  onToggle: (v: boolean) => void;
  onOpen: () => void;
  onExplorer: () => void;
}) {
  const dual = DUAL_TRACK[s.dual_track_status];
  const loc = LOCALIZATION[s.localization_mode];
  const disabled = s.enabled_state === "disabled";
  const showDual = s.dual_track_status !== "up_to_date" && s.dual_track_status !== "untracked";
  return (
    <div
      onClick={onOpen}
      onDoubleClick={onExplorer}
      className={cx(
        "row-cv group flex cursor-default items-center gap-3 border-b border-line/70 px-4 py-2 transition-colors",
        checked ? "bg-pine-soft/60" : "hover:bg-surface",
        disabled && !checked && "bg-canvas/40",
      )}
      style={{ containIntrinsicSize: s.summary_zh ? "auto 76px" : "auto 58px" }}
    >
      <Checkbox checked={checked} onChange={onCheck} />
      <div className={cx(disabled && "opacity-55 grayscale-[35%]")}>
        <ModAvatar suite={s} size="md" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-center gap-1.5">
          <span className={cx("truncate text-[13.5px] font-semibold", disabled ? "text-ink-mute" : "text-ink")} title={s.display_name}>
            {s.display_name}
          </span>
          {s.component_count > 1 && (
            <span className="num shrink-0 rounded bg-linen px-1 text-[10.5px] text-ink-mute" title="组件数（已启用/总数）">
              {s.enabled_count}/{s.component_count}
            </span>
          )}
          {s.localization_mode !== "untranslated" && (
            <Badge size="xs" tone={loc.tone} title={loc.hint}>
              {loc.label}
            </Badge>
          )}
          {showDual && (
            <Badge size="xs" tone={dual.tone} title={dual.hint}>
              {dual.label}
            </Badge>
          )}
          {s.missing_dep_count > 0 && (
            <Badge size="xs" tone="clay" title="缺失 / 被禁用 / 版本过低的必需前置">
              缺前置 {s.missing_dep_count}
            </Badge>
          )}
          {s.smapi_log_error_count > 0 && (
            <Badge size="xs" tone="clay" title="SMAPI 日志红字报错">
              报错 {s.smapi_log_error_count}
            </Badge>
          )}
          {s.smapi_log_warning_count > 0 && s.smapi_log_error_count === 0 && (
            <Badge size="xs" tone="amber">
              警告 {s.smapi_log_warning_count}
            </Badge>
          )}
          {s.deferred_until_translation && (
            <Badge size="xs" tone="amber">
              暂缓
            </Badge>
          )}
        </div>
        <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[11.5px] text-ink-mute">
          <VersionJump from={s.installed_version} to={s.latest_version} className="text-[11.5px]" />
          <span className="text-ink-faint">·</span>
          <span className="max-w-[120px] shrink-0 truncate">{s.author}</span>
          <span className="text-ink-faint">·</span>
          <span className="shrink-0 whitespace-nowrap text-amber-ink/80">{s.category}</span>
          <span className="text-ink-faint">·</span>
          <span className="num hidden truncate text-ink-faint md:inline">{s.primary_unique_id}</span>
          <span className="hidden shrink-0 whitespace-nowrap text-ink-faint xl:inline">{PRIORITY[s.priority_tier].short}</span>
          {s.tags.map((t) => (
            <span key={t} className="hidden shrink-0 rounded-full bg-pine-soft px-1.5 text-[10.5px] text-pine xl:inline">
              #{t}
            </span>
          ))}
        </div>
        <SummaryLine text={s.summary_zh} className={cx(disabled && "opacity-70")} />
      </div>
      <div className="hidden w-[150px] shrink-0 items-center gap-1 xl:flex">
        <Chip mono>{formatBytes(s.disk_bytes)}</Chip>
        {s.last_load_ms != null && s.last_load_ms > 0 && (
          <Chip mono className={s.last_load_ms > 1000 ? "bg-amber-soft text-amber-ink" : undefined}>
            {formatMs(s.last_load_ms)}
          </Chip>
        )}
      </div>
      <div className="flex w-[86px] shrink-0 items-center justify-end gap-2">
        <span className={cx("text-[11px]", s.enabled_state === "enabled" ? "text-pine" : s.enabled_state === "partial" ? "text-amber-ink" : "text-ink-faint")}>
          {s.enabled_state === "enabled" ? "启用" : s.enabled_state === "partial" ? "部分" : "禁用"}
        </span>
        <Toggle
          size="sm"
          checked={s.enabled_state === "enabled"}
          partial={s.enabled_state === "partial"}
          loading={busy}
          disabled={locked}
          label={`${s.enabled_state === "disabled" ? "启用" : "禁用"} ${s.display_name}（. 前缀原地切换）`}
          onChange={(v) => onToggle(s.enabled_state === "partial" ? true : v)}
        />
      </div>
      <div className="flex w-[60px] shrink-0 justify-end opacity-60 transition-opacity group-hover:opacity-100" onClick={(e) => e.stopPropagation()}>
        <IconButton size="sm" label="在资源管理器中打开" onClick={onExplorer}>
          <FolderOpen className="size-3.5" />
        </IconButton>
        <IconButton size="sm" label="查看详情" onClick={onOpen}>
          <PanelRightOpen className="size-3.5" />
        </IconButton>
      </div>
    </div>
  );
}

function BatchBar({
  count,
  categories,
  disabled,
  onEnable,
  onDisable,
  onMove,
  onTag,
  onUninstall,
  onClear,
}: {
  count: number;
  categories: string[];
  disabled: boolean;
  onEnable: () => void;
  onDisable: () => void;
  onMove: (c: string) => void;
  onTag: (t: string) => void;
  onUninstall: () => void;
  onClear: () => void;
}) {
  const [moveOpen, setMoveOpen] = useState(false);
  const [tagOpen, setTagOpen] = useState(false);
  const [tagText, setTagText] = useState("");
  return (
    <div className="flex shrink-0 animate-fade-in items-center gap-2 border-b border-pine-line bg-pine-soft px-4 py-2">
      <CheckSquare className="size-4 text-pine" />
      <span className="text-[12.5px] font-semibold text-pine">
        已选 <span className="num">{count}</span> 个
      </span>
      <div className="mx-1 h-5 w-px bg-pine-line" />
      <Button size="xs" variant="primary" icon={<Power className="size-3.5" />} disabled={disabled} onClick={onEnable}>
        批量启用
      </Button>
      <Button size="xs" variant="secondary" icon={<PowerOff className="size-3.5" />} disabled={disabled} onClick={onDisable}>
        批量禁用
      </Button>
      <div className="relative">
        <Button size="xs" variant="secondary" icon={<FolderInput className="size-3.5" />} disabled={disabled} onClick={() => setMoveOpen((v) => !v)}>
          移动分类
        </Button>
        <Popover open={moveOpen} onClose={() => setMoveOpen(false)} className="w-[220px]">
          <ul className="scroll-thin max-h-[280px] overflow-y-auto p-1">
            {categories.map((c) => (
              <li key={c}>
                <button
                  type="button"
                  className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-[12.5px] hover:bg-linen"
                  onClick={() => {
                    setMoveOpen(false);
                    onMove(c);
                  }}
                >
                  <FolderOpen className="size-3.5 text-amber" />
                  {c}
                  <ChevronRight className="ml-auto size-3 text-ink-faint" />
                </button>
              </li>
            ))}
          </ul>
        </Popover>
      </div>
      <div className="relative">
        <Button size="xs" variant="secondary" icon={<Tags className="size-3.5" />} onClick={() => setTagOpen((v) => !v)}>
          批量打标签
        </Button>
        <Popover open={tagOpen} onClose={() => setTagOpen(false)} className="w-[240px] p-2.5">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (!tagText.trim()) return;
              onTag(tagText.trim());
              setTagText("");
              setTagOpen(false);
            }}
            className="flex gap-1.5"
          >
            <input autoFocus className="field h-8" placeholder="标签名，如「必装」" value={tagText} onChange={(e) => setTagText(e.target.value)} />
            <Button size="sm" variant="primary" type="submit">
              添加
            </Button>
          </form>
        </Popover>
      </div>
      <Button size="xs" variant="danger-ghost" icon={<Trash2 className="size-3.5" />} disabled={disabled} onClick={onUninstall}>
        移入回收站卸载
      </Button>
      <div className="flex-1" />
      <Button size="xs" variant="ghost" icon={<X className="size-3.5" />} onClick={onClear}>
        取消选择
      </Button>
    </div>
  );
}

function NewCategoryModal({ open, onClose, onCreated }: { open: boolean; onClose: () => void; onCreated: () => void }) {
  const toast = useToast();
  const [name, setName] = useState("[2]");
  const [saving, setSaving] = useState(false);
  if (!open) return null;
  const create = async () => {
    setSaving(true);
    try {
      const c = await api.createCategoryFolder({ name: name.trim() });
      toast.success("已新建分类目录", `Mods/${c.name}`);
      onCreated();
      onClose();
      setName("[2]");
    } catch (e) {
      toast.error("新建分类失败", e);
    } finally {
      setSaving(false);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-md"
      icon={
        <ModalIcon tone="amber">
          <FolderPlus className="size-4" />
        </ModalIcon>
      }
      title="新建中文分类文件夹"
      subtitle="在 Mods/ 顶层创建，用于整理 Mod（不影响加载）"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={saving} disabled={!name.trim()} onClick={create}>
            创建
          </Button>
        </>
      }
    >
      <Field label="分类名称" hint="建议用 [序号]名称 前缀排序，例如 [2]NPC扩充、[3]家具装饰">
        <input
          autoFocus
          className="field"
          value={name}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && name.trim() && create()}
        />
      </Field>
    </Modal>
  );
}
