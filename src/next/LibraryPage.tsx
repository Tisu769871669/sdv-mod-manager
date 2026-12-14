// 我的模组：列表 / 封面网格两种视图（均为虚拟滚动）、即时搜索（含拼音首字母）、分类与标签筛选、批量操作
import { memo, useDeferredValue, useMemo, useState, type ReactNode } from "react";
import { ArrowDownUp, BookText, ChevronRight, FolderInput, FolderPlus, Images, Keyboard, LayoutGrid, Languages, List, Power, PowerOff, RefreshCw, Search, Tag as TagIcon, Tags, Trash2, Wrench, X } from "lucide-react";
import type { ModSuite } from "../lib/ipc-types";
import { api, isTauriRuntime } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBytes, formatMs, formatNumber } from "../lib/format";
import { Modal, ModalIcon, Popover, useToast } from "../components/overlays";
import { useModActions } from "../components/DisableImpactModal";
import { avatarStore, ModAvatar } from "../components/ModAvatar";
import { useSummaryBatch } from "../components/SummaryTools";
import { Field } from "../components/ui";
import { NBtn, NSwitch, Segmented, Skeleton, Tag } from "./kit";
import { BUCKET_LABEL, bucketCounts, filterSuites, prettyCategory, useAllSuites, type Bucket } from "./model";
import { VirtualGrid, VirtualList } from "./Virtual";
import { statusChips, zhLabel } from "./words";
import { setUi } from "./ui-store";

type SortKey = "name" | "status" | "category" | "size" | "load_time" | "priority";
const SORTS: { v: SortKey; label: string }[] = [
  { v: "name", label: "按名称" },
  { v: "status", label: "按启用状态" },
  { v: "category", label: "按分类" },
  { v: "size", label: "按占用空间" },
  { v: "load_time", label: "按加载耗时" },
  { v: "priority", label: "按类型（前置在前）" },
];
const TIER_RANK = { framework: 0, expansion: 1, normal: 2, cosmetic: 3 } as const;
const VIEW_KEY = "sdv.library.view";

const collator = new Intl.Collator("zh-Hans-CN");
const sortName = (n: string) => n.replace(/^\[[^\]]*\]\s*/, "");

/** 排序只在列表或排序方式变化时做一次；输入搜索词时只过滤，不再重新排序 */
function sortSuites(items: ModSuite[], key: SortKey) {
  const names = new Map(items.map((s) => [s, sortName(s.display_name)]));
  const name = (a: ModSuite, b: ModSuite) => collator.compare(names.get(a)!, names.get(b)!);
  return [...items].sort((a, b) => {
    switch (key) {
      case "status":
        return (a.enabled_state === "disabled" ? 1 : 0) - (b.enabled_state === "disabled" ? 1 : 0) || name(a, b);
      case "category":
        return collator.compare(a.category, b.category) || name(a, b);
      case "size":
        return b.disk_bytes - a.disk_bytes;
      case "load_time":
        return (b.last_load_ms ?? 0) - (a.last_load_ms ?? 0);
      case "priority":
        return TIER_RANK[a.priority_tier] - TIER_RANK[b.priority_tier] || name(a, b);
      default:
        return name(a, b);
    }
  });
}

export default function LibraryPage() {
  const { openSuite, gameRunning, overview, bump, navigate } = useApp();
  const { toggle, uninstall, pending } = useModActions();
  const toast = useToast();
  const list = useAllSuites();
  const tags = useAsync(() => api.listAllTags(), [list.data]);
  const summary = useSummaryBatch();
  const [bucket, setBucket] = useState<Bucket | "direct_cn">("all");
  const [category, setCategory] = useState<string | null>(null);
  const [tag, setTag] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<SortKey>("name");
  const [view, setView] = useState<"list" | "grid">(() => (localStorage.getItem(VIEW_KEY) as "grid") || "list");
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [toolsOpen, setToolsOpen] = useState(false);
  const [tagOpen, setTagOpen] = useState(false);
  const [newCat, setNewCat] = useState(false);
  const [syncingCovers, setSyncingCovers] = useState(false);
  const q = useDeferredValue(query);

  useIntent("library", (i) => {
    setBucket(i.bucket ?? "all");
    setCategory(i.category ?? null);
    setTag(i.tag ?? null);
    if (i.search != null) setQuery(i.search);
    setSel(new Set());
  });

  const all = useMemo(() => list.data?.items ?? [], [list.data]);
  const counts = useMemo(() => bucketCounts(all), [all]);
  const directCn = useMemo(() => all.filter((s) => s.localization_mode === "direct_content_cn").length, [all]);
  const sorted = useMemo(() => sortSuites(all, sort), [all, sort]);
  const items = useMemo(() => {
    let r = bucket === "direct_cn" ? sorted.filter((s) => s.localization_mode === "direct_content_cn") : sorted;
    r = filterSuites(r, bucket === "direct_cn" ? "all" : bucket, category, q);
    if (tag) r = r.filter((s) => s.tags.includes(tag));
    return r;
  }, [sorted, bucket, category, q, tag]);
  const cats = overview?.categories ?? [];
  const catInfo = cats.find((c) => c.name === category);
  const selected = all.filter((s) => sel.has(s.suite_key));
  const filtered = category || tag || bucket !== "all" || q;
  const resetKey = `${bucket}|${category}|${tag}|${q}|${sort}`;

  const setViewP = (v: "list" | "grid") => {
    setView(v);
    localStorage.setItem(VIEW_KEY, v);
  };
  const check = (s: ModSuite, v: boolean) =>
    setSel((p) => {
      const n = new Set(p);
      if (v) n.add(s.suite_key);
      else n.delete(s.suite_key);
      return n;
    });
  const onToggle = (s: ModSuite, v: boolean) => toggle({ target_type: "suite", targets: [s.suite_key], enable: s.enabled_state === "partial" ? true : v, label: s.display_name });
  const openExplorer = (s: ModSuite) => {
    const rel = s.components[0]?.rel_path;
    if (!rel || !overview) return;
    api
      .openPathInExplorer({ path: `${overview.mods_dir}\\${rel.replace(/\//g, "\\")}` })
      .then((r) => !isTauriRuntime() && r.message && toast.info("资源管理器", r.message))
      .catch((e) => toast.error("打不开文件夹", e));
  };
  const syncCovers = async () => {
    setSyncingCovers(true);
    try {
      const r = await api.syncNexusThumbnails({ suite_keys: null, download_local_cache: true });
      avatarStore.invalidateAll();
      toast.success("封面图更新好了", `新拿到 ${r.fetched_urls} 张封面，已存到本地 ${r.downloaded_files} 张${r.failed ? `，${r.failed} 张没拿到` : ""}`);
      bump();
    } catch (e) {
      toast.error("封面图没拿到", e);
    } finally {
      setSyncingCovers(false);
    }
  };
  const batchMove = async (target: string) => {
    let ok = 0;
    for (const s of selected) {
      try {
        await api.moveSuiteCategory({ suite_key: s.suite_key, target_category: target });
        ok++;
      } catch (e) {
        toast.error(`「${s.display_name}」没能移动`, e);
        break;
      }
    }
    if (ok) toast.success(`已把 ${ok} 个模组移到「${prettyCategory(target)}」`);
    setSel(new Set());
    bump();
  };
  const batchTag = async (t: string) => {
    for (const s of selected) {
      if (s.tags.includes(t)) continue;
      try {
        await api.setSuiteTags({ suite_key: s.suite_key, tags: [...s.tags, t] });
      } catch (e) {
        toast.error("没能加标签", e);
        return;
      }
    }
    toast.success(`已给 ${selected.length} 个模组加上「${t}」`);
    bump();
  };

  const header = (
    <div className="space-y-3 px-6 pb-3">
      <div className="flex flex-wrap items-center gap-3">
        <div className="mr-auto">
          <h1 className="text-[24px] leading-tight font-bold tracking-tight">我的模组</h1>
          <p className="text-[13px] text-n-text-3">
            共 {formatNumber(counts.all)} 个 · {formatNumber(counts.enabled)} 个已启用
            <span className="sr-only">。在列表里可以用方向键上下移动，回车打开详情。</span>
          </p>
        </div>
        <label className="relative flex h-11 w-full max-w-[380px] min-w-[220px] flex-1 items-center">
          <Search className="pointer-events-none absolute left-3.5 size-4 text-n-text-3" />
          <input
            data-mod-search
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
            placeholder="搜名称、作者、简介，或拼音首字母（如 sve、lc）"
            aria-label="搜索我的模组（Ctrl+F）"
            className="h-full w-full rounded-full border border-n-line bg-n-surface pr-9 pl-10 text-[14px] text-n-text shadow-[var(--n-shadow-1)] placeholder:text-n-text-4 focus:border-n-accent focus:outline-none"
          />
          {query && (
            <button type="button" aria-label="清空搜索" onClick={() => setQuery("")} className="absolute right-3 rounded-full p-0.5 text-n-text-3 hover:text-n-text">
              <X className="size-4" />
            </button>
          )}
        </label>
        <div className="flex rounded-full border border-n-line bg-n-surface p-0.5 shadow-[var(--n-shadow-1)]" role="radiogroup" aria-label="显示方式">
          {(["list", "grid"] as const).map((v) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={view === v}
              aria-label={v === "list" ? "列表视图" : "封面视图"}
              title={v === "list" ? "列表视图" : "封面视图"}
              onClick={() => setViewP(v)}
              className={cx("grid size-9 place-items-center rounded-full", view === v ? "bg-n-season text-white" : "text-n-text-3 hover:text-n-text")}
            >
              {v === "list" ? <List className="size-4" /> : <LayoutGrid className="size-4" />}
            </button>
          ))}
        </div>
        <div className="relative">
          <NBtn variant="secondary" className="!h-10 !rounded-full" icon={<Wrench className="size-4" />} onClick={() => setToolsOpen((v) => !v)} aria-expanded={toolsOpen}>
            <span className="max-[1280px]:hidden">整理工具</span>
          </NBtn>
          <Popover open={toolsOpen} onClose={() => setToolsOpen(false)} anchorClass="right-0 top-full mt-2" className="w-[300px] p-1.5">
            <ToolItem icon={<Images className="size-4" />} label="更新所有封面图" hint="从 N 网拿封面，存到本地" busy={syncingCovers} onClick={() => (setToolsOpen(false), void syncCovers())} />
            <ToolItem icon={<BookText className="size-4" />} label="拉取所有模组简介" hint="从 N 网拿作者简介，已有的自动跳过" busy={summary.syncing} onClick={() => (setToolsOpen(false), void summary.syncSummaries())} />
            <ToolItem icon={<Languages className="size-4" />} label="把简介翻译成中文" hint="列表里每个模组下面显示一句中文说明" onClick={() => (setToolsOpen(false), summary.openTranslate())} />
            <ToolItem icon={<Keyboard className="size-4" />} label="按键速查 / 按键冲突" hint="看看哪些模组抢了同一个按键" onClick={() => (setToolsOpen(false), setUi({ hotkeys: true }))} />
            <ToolItem icon={<FolderPlus className="size-4" />} label="新建分类文件夹" hint="在 Mods 里多建一个分类，用来整理" onClick={() => (setToolsOpen(false), setNewCat(true))} />
            <ToolItem icon={<RefreshCw className="size-4" />} label="刷新列表" onClick={() => (setToolsOpen(false), list.reload())} />
          </Popover>
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2.5">
        <Segmented
          ariaLabel="按状态筛选"
          value={bucket === "direct_cn" ? "all" : bucket}
          onChange={(b) => setBucket(b)}
          items={(Object.keys(BUCKET_LABEL) as Bucket[]).map((b) => ({
            value: b,
            label: BUCKET_LABEL[b],
            count: counts[b],
            tone: b === "issues" ? "danger" : b === "updatable" ? "info" : undefined,
          }))}
        />
        {directCn > 0 && (
          <button
            type="button"
            aria-pressed={bucket === "direct_cn"}
            onClick={() => setBucket(bucket === "direct_cn" ? "all" : "direct_cn")}
            title="这些模组的汉化直接改在原文件里，更新本体会把中文覆盖掉"
            className={cx("h-10 rounded-[var(--n-radius)] border px-3 text-[13px] font-medium", bucket === "direct_cn" ? "border-n-warn bg-n-warn-soft text-n-warn-ink" : "border-n-line text-n-text-2 hover:border-n-line-strong")}
          >
            汉化易丢失 <span className="num text-[11.5px]">{directCn}</span>
          </button>
        )}
        <div className="relative">
          <button
            type="button"
            onClick={() => setTagOpen((v) => !v)}
            aria-expanded={tagOpen}
            className={cx("flex h-10 items-center gap-1.5 rounded-[var(--n-radius)] border px-3 text-[13px] font-medium", tag ? "border-n-season bg-n-season-soft text-n-season-ink" : "border-n-line text-n-text-2 hover:border-n-line-strong")}
          >
            <TagIcon className="size-3.5" />
            {tag ? `#${tag}` : "标签"}
          </button>
          <Popover open={tagOpen} onClose={() => setTagOpen(false)} className="w-[280px] p-3">
            {(tags.data ?? []).length === 0 ? (
              <p className="text-[13px] text-n-text-3">还没有标签。多选模组后可以「加标签」。</p>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {tags.data!.map((t) => (
                  <button
                    key={t.tag}
                    type="button"
                    onClick={() => (setTag(tag === t.tag ? null : t.tag), setTagOpen(false))}
                    className={cx("inline-flex h-7 items-center gap-1 rounded-full border px-2.5 text-[12.5px]", tag === t.tag ? "border-n-season bg-n-season text-white" : "border-n-line hover:border-n-line-strong")}
                  >
                    #{t.tag} <span className="num opacity-70">{t.count}</span>
                  </button>
                ))}
              </div>
            )}
          </Popover>
        </div>
        <label className="flex items-center gap-1.5 text-[13px] text-n-text-3">
          <ArrowDownUp className="size-3.5" />
          <span className="sr-only">排序</span>
          <select value={sort} onChange={(e) => setSort(e.target.value as SortKey)} className="field h-10 w-[150px] rounded-[var(--n-radius)]">
            {SORTS.map((s) => (
              <option key={s.v} value={s.v}>
                {s.label}
              </option>
            ))}
          </select>
        </label>
        {filtered && (
          <button
            type="button"
            onClick={() => {
              setBucket("all");
              setCategory(null);
              setTag(null);
              setQuery("");
            }}
            className="flex h-8 items-center gap-1 rounded-full px-3 text-[13px] font-medium text-n-accent hover:bg-n-accent-soft"
          >
            <X className="size-3.5" />
            清除筛选（{formatNumber(items.length)} 个结果）
          </button>
        )}
      </div>
      <div className="flex items-center gap-2">
        <div className="scroll-thin -mx-1 flex min-w-0 flex-1 gap-2 overflow-x-auto px-1 pb-1" role="group" aria-label="按分类筛选">
          <CatChip active={!category} onClick={() => setCategory(null)} label="全部分类" />
          {cats.map((c) => (
            <CatChip key={c.name} active={category === c.name} onClick={() => setCategory(category === c.name ? null : c.name)} label={prettyCategory(c.name)} count={c.total} dot={c.issues > 0} />
          ))}
        </div>
        {catInfo && (
          <div className="flex shrink-0 items-center gap-1.5 pb-1">
            <NBtn size="sm" icon={<Power className="size-3.5" />} disabled={gameRunning || catInfo.total === 0 || catInfo.disabled === 0} onClick={() => toggle({ target_type: "category", targets: [catInfo.name], enable: true, label: `「${prettyCategory(catInfo.name)}」全部模组` })}>
              全部启用
            </NBtn>
            <NBtn size="sm" icon={<PowerOff className="size-3.5" />} disabled={gameRunning || catInfo.total === catInfo.disabled} onClick={() => toggle({ target_type: "category", targets: [catInfo.name], enable: false, label: `「${prettyCategory(catInfo.name)}」全部模组` })}>
              全部停用
            </NBtn>
          </div>
        )}
      </div>
    </div>
  );

  let body: ReactNode;
  if (list.error && !list.data) {
    body = (
      <div className="p-12 text-center" role="alert">
        <p className="text-[16px] font-semibold">模组列表没读出来</p>
        <p className="mt-1 text-[13px] text-n-text-3">可能是 Mods 文件夹路径不对，或者文件被别的程序占用了。</p>
        <div className="mt-4 flex justify-center gap-2">
          <NBtn variant="primary" onClick={list.reload}>
            再试一次
          </NBtn>
          <NBtn onClick={() => setUi({ onboarding: true })}>检查游戏路径</NBtn>
        </div>
      </div>
    );
  } else if (!list.data) {
    body = (
      <div className="space-y-3 p-5" aria-busy="true" aria-label="正在加载模组列表">
        {Array.from({ length: 8 }, (_, i) => (
          <div key={i} className="flex items-center gap-4">
            <Skeleton className="size-11 rounded-[12px]" />
            <div className="flex-1 space-y-2">
              <Skeleton className="h-4 w-1/3" />
              <Skeleton className="h-3 w-2/3" />
            </div>
          </div>
        ))}
      </div>
    );
  } else if (items.length === 0) {
    body = (
      <div className="p-12 text-center">
        <p className="text-[16px] font-semibold">{all.length === 0 ? "还没有装任何模组" : "没找到符合条件的模组"}</p>
        <p className="mt-1 text-[13px] text-n-text-3">{all.length === 0 ? "去「发现新模组」挑几个，或把下载好的压缩包拖进窗口。" : "换个关键词试试，或者去 N 网上找找。"}</p>
        {q && (
          <NBtn className="mt-4" variant="primary" onClick={() => navigate("search", { tab: "online", search: q })}>
            去 N 网搜「{q}」
          </NBtn>
        )}
      </div>
    );
  } else if (view === "grid") {
    body = (
      <VirtualGrid
        className="scroll-thin min-h-0 flex-1"
        items={items}
        minColWidth={220}
        gap={16}
        padding={20}
        rowHeight={(w) => Math.round(w * 0.5625) + 112}
        getKey={(s) => s.suite_key}
        resetKey={resetKey}
        ariaLabel="模组列表（封面）"
        renderCell={(s) => (
          <Card s={s} checked={sel.has(s.suite_key)} selecting={sel.size > 0} busy={pending.has(s.suite_key)} locked={gameRunning} onCheck={(v) => check(s, v)} onToggle={(v) => onToggle(s, v)} onOpen={() => openSuite(s.suite_key)} />
        )}
      />
    );
  } else {
    body = (
      <VirtualList
        className="scroll-thin min-h-0 flex-1"
        items={items}
        rowHeight={68}
        getKey={(s) => s.suite_key}
        resetKey={resetKey}
        ariaLabel="模组列表"
        header={
          <div className="sticky top-0 z-[1] grid h-9 items-center gap-4 border-b border-n-line bg-n-surface px-5 text-[12px] font-medium text-n-text-3 [grid-template-columns:var(--lib-cols)]">
            <input
              type="checkbox"
              aria-label="全选当前列表"
              className="size-4 accent-[var(--n-accent)]"
              checked={items.length > 0 && items.every((s) => sel.has(s.suite_key))}
              ref={(el) => {
                if (el) el.indeterminate = sel.size > 0 && !items.every((s) => sel.has(s.suite_key));
              }}
              onChange={(e) => setSel(e.target.checked ? new Set(items.map((s) => s.suite_key)) : new Set())}
            />
            <span>模组</span>
            <span className="hidden min-[1600px]:block">简介</span>
            <span className="max-[1279px]:hidden">分类</span>
            <span className="max-[1279px]:hidden">版本</span>
            <span className="text-right max-[1439px]:hidden">占用 · 加载</span>
            <span className="text-right">启用</span>
          </div>
        }
        renderRow={(s) => (
          <Row
            s={s}
            checked={sel.has(s.suite_key)}
            selecting={sel.size > 0}
            busy={pending.has(s.suite_key)}
            locked={gameRunning}
            onCheck={(v) => check(s, v)}
            onToggle={(v) => onToggle(s, v)}
            onOpen={() => openSuite(s.suite_key)}
            onExplorer={() => openExplorer(s)}
          />
        )}
      />
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {header}
      <div
        className="relative mx-6 mb-5 flex min-h-0 flex-1 flex-col overflow-hidden rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface shadow-[var(--n-shadow-1)] [--lib-cols:18px_minmax(0,1fr)_120px_120px_130px_64px] min-[1600px]:[--lib-cols:18px_minmax(300px,1fr)_minmax(0,1fr)_120px_130px_130px_64px] max-[1439px]:[--lib-cols:18px_minmax(0,1fr)_120px_120px_64px] max-[1279px]:[--lib-cols:18px_minmax(0,1fr)_64px]"
        data-testid="library"
      >
        {body}
        {sel.size > 0 && (
          <BatchBar
            count={sel.size}
            locked={gameRunning}
            categories={cats.map((c) => c.name)}
            onEnable={() => toggle({ target_type: "suite", targets: [...sel], enable: true, label: `${sel.size} 个模组` }).then((ok) => ok && setSel(new Set()))}
            onDisable={() => toggle({ target_type: "suite", targets: [...sel], enable: false, label: `${sel.size} 个模组` }).then((ok) => ok && setSel(new Set()))}
            onMove={batchMove}
            onTag={batchTag}
            onUninstall={() => uninstall(selected).then((ok) => ok && setSel(new Set()))}
            onClear={() => setSel(new Set())}
          />
        )}
      </div>
      <NewCategoryModal open={newCat} onClose={() => setNewCat(false)} onCreated={bump} />
      {summary.modal}
    </div>
  );
}

function ToolItem({ icon, label, hint, onClick, busy }: { icon: ReactNode; label: string; hint?: string; onClick: () => void; busy?: boolean }) {
  return (
    <button type="button" onClick={onClick} disabled={busy} className="flex w-full items-start gap-3 rounded-[12px] px-3 py-2.5 text-left hover:bg-n-sunk disabled:opacity-60">
      <span className="mt-0.5 text-n-text-3">{busy ? <RefreshCw className="size-4 animate-spin" /> : icon}</span>
      <span className="min-w-0">
        <span className="block text-[13.5px] font-medium">{label}</span>
        {hint && <span className="block text-[12px] text-n-text-3">{hint}</span>}
      </span>
    </button>
  );
}

function CatChip({ active, onClick, label, count, dot }: { active: boolean; onClick: () => void; label: string; count?: number; dot?: boolean }) {
  return (
    <button
      type="button"
      aria-pressed={active}
      onClick={onClick}
      className={cx(
        "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-full border px-3.5 text-[13px] font-medium transition-colors",
        active ? "border-n-season bg-n-season text-white" : "border-n-line bg-n-surface text-n-text-2 hover:border-n-line-strong hover:text-n-text",
      )}
    >
      {label}
      {count != null && <span className={cx("num text-[11.5px]", active ? "text-white/85" : "text-n-text-3")}>{count}</span>}
      {dot && !active && <span className="size-1.5 rounded-full bg-n-danger" aria-label="有问题" />}
    </button>
  );
}

/** 回调只依赖 s 与稳定的上下文函数，比较数据即可，避免搜索时整表重渲染 */
const sameItem = (a: ItemProps, b: ItemProps) => a.s === b.s && a.checked === b.checked && a.selecting === b.selecting && a.busy === b.busy && a.locked === b.locked;

interface ItemProps {
  s: ModSuite;
  checked: boolean;
  selecting: boolean;
  busy: boolean;
  locked: boolean;
  onCheck: (v: boolean) => void;
  onToggle: (v: boolean) => void;
  onOpen: () => void;
  onExplorer?: () => void;
}

const Row = memo(function Row({ s, checked, selecting, busy, locked, onCheck, onToggle, onOpen, onExplorer }: ItemProps) {
  const off = s.enabled_state === "disabled";
  const zh = zhLabel(s);
  const chips = statusChips(s);
  return (
    <div
      onDoubleClick={onExplorer}
      className={cx("group grid h-full items-center gap-4 border-b border-n-line/70 px-5 transition-colors [grid-template-columns:var(--lib-cols)]", checked ? "bg-n-accent-soft" : "hover:bg-n-bg/70")}
    >
      <input
        type="checkbox"
        aria-label={`选择 ${s.display_name}`}
        checked={checked}
        onChange={(e) => onCheck(e.target.checked)}
        className={cx("size-4 accent-[var(--n-accent)] transition-opacity", selecting || checked ? "opacity-100" : "opacity-0 group-hover:opacity-100 focus:opacity-100")}
      />
      <button type="button" data-row-focus="" onClick={onOpen} className="flex min-w-0 items-center gap-3.5 rounded-[10px] text-left" aria-label={`${s.display_name}，${off ? "已停用" : "已启用"}，查看详情`}>
        <span className={cx("shrink-0", off && "opacity-50 grayscale")}>
          <ModAvatar suite={s} size="lg" className="!size-11 !rounded-[12px]" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex min-w-0 items-center gap-1.5">
            <span className={cx("truncate text-[14.5px] font-semibold", off ? "text-n-text-3" : "text-n-text")}>{s.display_name}</span>
            {s.component_count > 1 && (
              <span className="num shrink-0 text-[11.5px] text-n-text-3" title={`包含 ${s.component_count} 个组件，已启用 ${s.enabled_count} 个`}>
                {s.enabled_count}/{s.component_count}
              </span>
            )}
            {zh && (
              <Tag tone={zh.tone} title={zh.hint}>
                {zh.label}
              </Tag>
            )}
            {chips.slice(0, 2).map((c) => (
              <Tag key={c.label} tone={c.tone} title={c.hint}>
                {c.label}
              </Tag>
            ))}
            {s.tags.slice(0, 2).map((t) => (
              <span key={t} className="hidden shrink-0 text-[11.5px] text-n-season-ink 2xl:inline">
                #{t}
              </span>
            ))}
          </span>
          <span className="mt-0.5 block truncate text-[12.5px] text-n-text-3 min-[1600px]:hidden">{s.summary_zh || `作者 ${s.author}`}</span>
          <span className="mt-0.5 hidden truncate text-[12.5px] text-n-text-3 min-[1600px]:block">作者 {s.author}</span>
        </span>
      </button>
      <span className={cx("hidden text-[13px] leading-snug min-[1600px]:line-clamp-2", s.summary_zh ? "text-n-text-2" : "text-n-text-3")}>{s.summary_zh || "还没有中文简介"}</span>
      <span className="truncate text-[13px] text-n-text-2 max-[1279px]:hidden">{prettyCategory(s.category)}</span>
      <span className="num truncate text-[13px] text-n-text-2 max-[1279px]:hidden">
        {s.installed_version}
        {s.has_base_update && s.latest_version && <span className="text-n-info"> → {s.latest_version}</span>}
      </span>
      <span className="num truncate text-right text-[12.5px] text-n-text-3 max-[1439px]:hidden">
        {formatBytes(s.disk_bytes)}
        {s.last_load_ms ? <span className={cx(s.last_load_ms > 1000 && "text-n-warn-ink")}> · {formatMs(s.last_load_ms)}</span> : null}
      </span>
      <span className="flex items-center justify-end gap-1">
        <NSwitch checked={s.enabled_state === "enabled"} partial={s.enabled_state === "partial"} busy={busy} disabled={locked} label={`${off ? "启用" : "停用"} ${s.display_name}`} onChange={onToggle} />
        <ChevronRight className="size-4 text-n-text-3 max-[1279px]:hidden" aria-hidden />
      </span>
    </div>
  );
}, sameItem);

const Card = memo(function Card({ s, checked, selecting, busy, locked, onCheck, onToggle, onOpen }: ItemProps) {
  const off = s.enabled_state === "disabled";
  const chips = statusChips(s);
  const zh = zhLabel(s);
  return (
    <div
      className={cx(
        "group relative flex h-full flex-col overflow-hidden rounded-[var(--n-radius-lg)] border bg-n-surface shadow-[var(--n-shadow-1)] transition-[border-color,transform,box-shadow] duration-200 hover:-translate-y-0.5 hover:shadow-[var(--n-shadow-2)]",
        checked ? "border-n-accent ring-2 ring-n-accent/40" : "border-n-line hover:border-n-line-strong",
      )}
    >
      <button type="button" data-row-focus="" onClick={onOpen} className="relative block aspect-[16/9] w-full overflow-hidden bg-n-sunk" aria-label={`${s.display_name}，${off ? "已停用" : "已启用"}，查看详情`}>
        <span className={cx("block size-full transition-transform duration-500 group-hover:scale-[1.03]", off && "opacity-45 grayscale")}>
          <ModAvatar suite={s} cover />
        </span>
        {chips.length > 0 && (
          <span className="absolute top-2.5 left-2.5 flex max-w-[80%] flex-wrap gap-1">
            {chips.slice(0, 2).map((c) => (
              <Tag key={c.label} tone={c.tone} title={c.hint} className="shadow-[var(--n-shadow-1)]">
                {c.label}
              </Tag>
            ))}
          </span>
        )}
        {off && <span className="absolute right-2.5 bottom-2.5 rounded-full bg-[#1b1713]/70 px-2.5 py-0.5 text-[12px] font-semibold text-white">已停用</span>}
      </button>
      <input
        type="checkbox"
        aria-label={`选择 ${s.display_name}`}
        checked={checked}
        onChange={(e) => onCheck(e.target.checked)}
        className={cx("absolute top-2.5 right-2.5 size-[18px] accent-[var(--n-accent)] transition-opacity", selecting || checked ? "opacity-100" : "opacity-0 group-hover:opacity-100 focus:opacity-100")}
      />
      <div className="flex min-h-0 flex-1 items-start gap-2 px-3.5 pt-3 pb-3">
        <div className="min-w-0 flex-1">
          <p className={cx("truncate text-[14.5px] font-semibold", off && "text-n-text-3")} title={s.display_name}>
            {s.display_name}
          </p>
          <p className="mt-0.5 truncate text-[12.5px] text-n-text-3">{s.summary_zh || `${s.author} · ${prettyCategory(s.category)}`}</p>
          <div className="mt-2 flex items-center gap-1.5">
            {zh && (
              <Tag tone={zh.tone} title={zh.hint}>
                {zh.label}
              </Tag>
            )}
            <span className="num truncate text-[12px] text-n-text-3">v{s.installed_version}</span>
          </div>
        </div>
        <NSwitch size="sm" checked={s.enabled_state === "enabled"} partial={s.enabled_state === "partial"} busy={busy} disabled={locked} label={`${off ? "启用" : "停用"} ${s.display_name}`} onChange={onToggle} />
      </div>
    </div>
  );
}, sameItem);

function BatchBar({
  count,
  locked,
  categories,
  onEnable,
  onDisable,
  onMove,
  onTag,
  onUninstall,
  onClear,
}: {
  count: number;
  locked: boolean;
  categories: string[];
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
    <div className="absolute inset-x-4 bottom-4 z-10 flex animate-pop-in flex-wrap items-center gap-2 rounded-[18px] border border-n-line-strong bg-n-raised px-4 py-2.5 shadow-[var(--n-shadow-2)]" role="toolbar" aria-label="批量操作">
      <span className="text-[14px] font-semibold">已选 {count} 个</span>
      <span className="flex-1" />
      <NBtn size="sm" variant="primary" icon={<Power className="size-3.5" />} disabled={locked} onClick={onEnable}>
        启用
      </NBtn>
      <NBtn size="sm" icon={<PowerOff className="size-3.5" />} disabled={locked} onClick={onDisable}>
        停用
      </NBtn>
      <div className="relative">
        <NBtn size="sm" icon={<FolderInput className="size-3.5" />} disabled={locked} onClick={() => setMoveOpen((v) => !v)}>
          移到分类
        </NBtn>
        <Popover open={moveOpen} onClose={() => setMoveOpen(false)} anchorClass="bottom-full mb-2 right-0" className="w-[220px] p-1">
          <ul className="scroll-thin max-h-[280px] overflow-y-auto">
            {categories.map((c) => (
              <li key={c}>
                <button type="button" className="w-full rounded-[10px] px-3 py-2 text-left text-[13.5px] hover:bg-n-sunk" onClick={() => (setMoveOpen(false), onMove(c))}>
                  {prettyCategory(c)}
                </button>
              </li>
            ))}
          </ul>
        </Popover>
      </div>
      <div className="relative">
        <NBtn size="sm" icon={<Tags className="size-3.5" />} onClick={() => setTagOpen((v) => !v)}>
          加标签
        </NBtn>
        <Popover open={tagOpen} onClose={() => setTagOpen(false)} anchorClass="bottom-full mb-2 right-0" className="w-[260px] p-2.5">
          <form
            className="flex gap-1.5"
            onSubmit={(e) => {
              e.preventDefault();
              if (!tagText.trim()) return;
              onTag(tagText.trim());
              setTagText("");
              setTagOpen(false);
            }}
          >
            <input autoFocus className="field h-9" placeholder="比如：必装、测试中" value={tagText} onChange={(e) => setTagText(e.target.value)} aria-label="标签名" />
            <NBtn size="sm" variant="primary" type="submit">
              添加
            </NBtn>
          </form>
        </Popover>
      </div>
      <NBtn size="sm" variant="ghost" className="text-n-danger" icon={<Trash2 className="size-3.5" />} disabled={locked} onClick={onUninstall}>
        卸载
      </NBtn>
      <NBtn size="sm" variant="ghost" icon={<X className="size-3.5" />} onClick={onClear}>
        取消选择
      </NBtn>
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
      toast.success("分类建好了", `Mods/${c.name}`);
      onCreated();
      onClose();
      setName("[2]");
    } catch (e) {
      toast.error("没能新建分类", e);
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
      title="新建分类文件夹"
      subtitle="只是用来整理，不影响模组加载"
      footer={
        <>
          <NBtn variant="ghost" onClick={onClose}>
            取消
          </NBtn>
          <NBtn variant="primary" loading={saving} disabled={!name.trim()} onClick={create}>
            创建
          </NBtn>
        </>
      }
    >
      <Field label="分类名称" hint="前面加 [序号] 可以控制排序，比如 [2]NPC扩充、[3]家具装饰">
        <input autoFocus className="field" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && name.trim() && create()} />
      </Field>
    </Modal>
  );
}
