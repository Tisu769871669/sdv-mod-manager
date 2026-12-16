// 我的模组：列表 / 封面网格两种视图（均为虚拟滚动，不做逐行动画）、即时搜索（含拼音首字母）、分类与标签筛选、批量操作
import { memo, useDeferredValue, useMemo, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { ArrowDownUp, BookText, Ellipsis, FolderInput, FolderPlus, Images, Keyboard, LayoutGrid, Languages, List, Power, PowerOff, RefreshCw, ShieldAlert, Tag as TagIcon, Tags, Trash2, X } from "lucide-react";
import type { ModSuite } from "../lib/ipc-types";
import { api, isTauriRuntime } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBytes, formatMs, formatNumber } from "../lib/format";
import { Modal, ModalIcon, Popover, useToast } from "../components/overlays";
import { useModActions } from "../components/DisableImpactModal";
import { avatarStore, ModAvatar } from "../components/ModAvatar";
import { useSummaryBatch } from "../components/SummaryTools";
import { Badge, Button, CheckboxBox, Field, Input, Menu, MenuItem, MenuSeparator, SearchBox, Segmented, Select, Skeleton, Switch } from "../components/ui";
import { BUCKET_LABEL, bucketCounts, compatFilter, filterSuites, isOff, prettyCategory, useAllSuites, type Bucket } from "./model";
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
        return (isOff(a) ? 1 : 0) - (isOff(b) ? 1 : 0) || name(a, b);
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
  const [bucket, setBucket] = useState<Bucket | "direct_cn" | "compat_problem" | "compat_unofficial" | "adds_to_save">("all");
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
  const compatProblem = useMemo(() => all.filter((s) => compatFilter(s, "compat_problem")).length, [all]);
  const compatUnofficial = useMemo(() => all.filter((s) => compatFilter(s, "compat_unofficial")).length, [all]);
  const addsToSave = useMemo(() => all.filter((s) => s.adds_to_save).length, [all]);
  const special = bucket === "direct_cn" || bucket === "compat_problem" || bucket === "compat_unofficial" || bucket === "adds_to_save";
  const sorted = useMemo(() => sortSuites(all, sort), [all, sort]);
  const items = useMemo(() => {
    let r =
      bucket === "direct_cn"
        ? sorted.filter((s) => s.localization_mode === "direct_content_cn")
        : bucket === "compat_problem" || bucket === "compat_unofficial"
          ? sorted.filter((s) => compatFilter(s, bucket))
          : bucket === "adds_to_save"
            ? sorted.filter((s) => s.adds_to_save)
            : sorted;
    r = filterSuites(r, special ? "all" : bucket, category, q);
    if (tag) r = r.filter((s) => s.tags.includes(tag));
    return r;
  }, [sorted, bucket, category, q, tag, special]);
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
    <div className="space-y-4 px-8 pt-[calc(var(--bar-h)+12px)] pb-4">
      <div className="flex flex-wrap items-end gap-4">
        <div className="mr-auto">
          <h1 className="text-title1 text-ink">我的模组</h1>
          <p className="num mt-1 text-footnote text-ink-3">
            {formatNumber(counts.all)} 个 · {formatNumber(counts.enabled)} 个已启用
            <span className="sr-only">。在列表里可以用方向键上下移动，回车打开详情。</span>
          </p>
        </div>
        <SearchBox
          size="lg"
          className="w-full max-w-[360px] min-w-[220px] flex-1"
          value={query}
          onChange={setQuery}
          placeholder="搜名称、作者、简介，或拼音首字母"
          ariaLabel="搜索我的模组（Ctrl+F）"
          inputProps={{ "data-mod-search": "" }}
        />
        <div className="flex rounded-ctl bg-fill-2 p-[3px]" role="radiogroup" aria-label="显示方式">
          {(["list", "grid"] as const).map((v) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={view === v}
              aria-label={v === "list" ? "列表视图" : "封面视图"}
              title={v === "list" ? "列表视图" : "封面视图"}
              onClick={() => setViewP(v)}
              className={cx("grid h-[34px] w-9 place-items-center rounded-sm transition-colors duration-200", view === v ? "bg-thumb text-ink shadow-card" : "text-ink-3 hover:text-ink")}
            >
              {v === "list" ? <List className="size-4" /> : <LayoutGrid className="size-4" />}
            </button>
          ))}
        </div>
        <div className="relative">
          <Button variant="secondary" className="h-10 rounded-ctl" icon={<Ellipsis className="size-4" />} onClick={() => setToolsOpen((v) => !v)} aria-expanded={toolsOpen} aria-label="整理工具">
            <span className="max-[1280px]:hidden">整理工具</span>
          </Button>
          <Popover open={toolsOpen} onClose={() => setToolsOpen(false)} anchorClass="right-0 top-full mt-2" className="w-[300px]">
            <Menu label="整理工具">
              <MenuItem icon={syncingCovers ? <RefreshCw className="animate-spin" /> : <Images />} hint="从 N 网拿封面，存到本地" disabled={syncingCovers} onClick={() => (setToolsOpen(false), void syncCovers())}>
                更新所有封面图
              </MenuItem>
              <MenuItem icon={<BookText />} hint="从 N 网拿作者简介，已有的自动跳过" disabled={summary.syncing} onClick={() => (setToolsOpen(false), void summary.syncSummaries())}>
                拉取所有模组简介
              </MenuItem>
              <MenuItem icon={<Languages />} hint="列表里每个模组下面显示一句中文说明" onClick={() => (setToolsOpen(false), summary.openTranslate())}>
                把简介翻译成中文
              </MenuItem>
              <MenuSeparator />
              <MenuItem icon={<Keyboard />} hint="看看哪些模组抢了同一个按键" onClick={() => (setToolsOpen(false), setUi({ hotkeys: true }))}>
                按键速查 / 按键冲突
              </MenuItem>
              <MenuItem icon={<FolderPlus />} hint="在 Mods 里多建一个分类，用来整理" onClick={() => (setToolsOpen(false), setNewCat(true))}>
                新建分类文件夹
              </MenuItem>
              <MenuItem icon={<RefreshCw />} onClick={() => (setToolsOpen(false), list.reload())}>
                刷新列表
              </MenuItem>
            </Menu>
          </Popover>
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2.5">
        <Segmented
          ariaLabel="按状态筛选"
          value={special ? "all" : (bucket as Bucket)}
          onChange={(b) => setBucket(b)}
          items={(Object.keys(BUCKET_LABEL) as Bucket[]).map((b) => ({
            value: b,
            label: BUCKET_LABEL[b],
            count: counts[b],
            tone: b === "issues" ? "danger" : undefined,
          }))}
        />
        {(compatProblem > 0 || bucket === "compat_problem") && (
          <FilterButton
            data-testid="filter-compat-problem"
            active={bucket === "compat_problem"}
            onClick={() => setBucket(bucket === "compat_problem" ? "all" : "compat_problem")}
            title="SMAPI 官方兼容列表标为已损坏、已停更或已过时的模组"
          >
            已损坏 <span className="num text-ink-4">{compatProblem}</span>
          </FilterButton>
        )}
        {(compatUnofficial > 0 || bucket === "compat_unofficial") && (
          <FilterButton
            data-testid="filter-compat-unofficial"
            active={bucket === "compat_unofficial"}
            onClick={() => setBucket(bucket === "compat_unofficial" ? "all" : "compat_unofficial")}
            title="作者没更新，但有网友做的非官方修复版"
          >
            有修复版 <span className="num text-ink-4">{compatUnofficial}</span>
          </FilterButton>
        )}
        {(addsToSave > 0 || bucket === "adds_to_save") && (
          <FilterButton
            data-testid="filter-adds-to-save"
            active={bucket === "adds_to_save"}
            onClick={() => setBucket(bucket === "adds_to_save" ? "all" : "adds_to_save")}
            title="会往存档里加物品、地点、角色、建筑、作物或农场类型的模组。停用它们前要小心，存档里用到的东西可能会出问题"
          >
            <ShieldAlert className="size-3.5" />
            会往存档里加东西 <span className="num text-ink-4">{addsToSave}</span>
          </FilterButton>
        )}
        {directCn > 0 && (
          <FilterButton active={bucket === "direct_cn"} onClick={() => setBucket(bucket === "direct_cn" ? "all" : "direct_cn")} title="这些模组可能把中文直接写进了原文件。这只是扫描时的初步判断，更新时管家会逐个文件再核对一次，真会丢中文才会停下来问你。不算问题，只是提个醒">
            可能直改中文 <span className="num text-ink-4">{directCn}</span>
          </FilterButton>
        )}
        <div className="relative">
          <FilterButton active={!!tag} onClick={() => setTagOpen((v) => !v)} aria-expanded={tagOpen}>
            <TagIcon className="size-3.5" />
            {tag ? `#${tag}` : "标签"}
          </FilterButton>
          <Popover open={tagOpen} onClose={() => setTagOpen(false)} className="w-[280px] p-3">
            {(tags.data ?? []).length === 0 ? (
              <p className="text-footnote text-ink-3">还没有标签。多选模组后可以「加标签」。</p>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {tags.data!.map((t) => (
                  <button
                    key={t.tag}
                    type="button"
                    onClick={() => (setTag(tag === t.tag ? null : t.tag), setTagOpen(false))}
                    className={cx("inline-flex h-7 items-center gap-1 rounded-full px-2.5 text-footnote transition-colors", tag === t.tag ? "bg-accent text-on-accent" : "bg-fill-2 text-ink-2 hover:bg-fill-3")}
                  >
                    #{t.tag} <span className="num opacity-70">{t.count}</span>
                  </button>
                ))}
              </div>
            )}
          </Popover>
        </div>
        <label className="relative flex items-center text-ink-3">
          <ArrowDownUp className="pointer-events-none absolute left-2.5 size-3.5" />
          <span className="sr-only">排序</span>
          <Select aria-label="排序" value={sort} onChange={(e) => setSort(e.target.value as SortKey)} className="h-[34px] w-auto rounded-ctl pl-8 text-footnote">
            {SORTS.map((s) => (
              <option key={s.v} value={s.v}>
                {s.label}
              </option>
            ))}
          </Select>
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
            className="flex h-8 items-center gap-1 rounded-full px-2.5 text-footnote font-medium text-accent-ink hover:bg-accent-soft"
          >
            <X className="size-3.5" />
            清除筛选（{formatNumber(items.length)} 个结果）
          </button>
        )}
      </div>
      <div className="flex items-center gap-2">
        <div className="scroll-thin -mx-1 flex min-w-0 flex-1 gap-1.5 overflow-x-auto px-1 pb-1" role="group" aria-label="按分类筛选">
          <CatChip active={!category} onClick={() => setCategory(null)} label="全部分类" />
          {cats.map((c) => (
            <CatChip key={c.name} active={category === c.name} onClick={() => setCategory(category === c.name ? null : c.name)} label={prettyCategory(c.name)} count={c.total} />
          ))}
        </div>
        {catInfo && (
          <div className="flex shrink-0 items-center gap-1.5 pb-1">
            <Button size="sm" variant="secondary" icon={<Power className="size-3.5" />} disabled={gameRunning || catInfo.total === 0 || catInfo.disabled === 0} onClick={() => toggle({ target_type: "category", targets: [catInfo.name], enable: true, label: `「${prettyCategory(catInfo.name)}」全部模组` })}>
              全部启用
            </Button>
            <Button size="sm" variant="secondary" icon={<PowerOff className="size-3.5" />} disabled={gameRunning || catInfo.total === catInfo.disabled} onClick={() => toggle({ target_type: "category", targets: [catInfo.name], enable: false, label: `「${prettyCategory(catInfo.name)}」全部模组` })}>
              全部停用
            </Button>
          </div>
        )}
      </div>
    </div>
  );

  let body: ReactNode;
  if (list.error && !list.data) {
    body = (
      <div className="p-12 text-center" role="alert">
        <p className="text-title3 text-ink">模组列表没读出来</p>
        <p className="mt-1.5 text-footnote text-ink-3">可能是 Mods 文件夹路径不对，或者文件被别的程序占用了。</p>
        <div className="mt-5 flex justify-center gap-2">
          <Button variant="primary" onClick={list.reload}>
            再试一次
          </Button>
          <Button variant="secondary" onClick={() => setUi({ onboarding: true })}>
            检查游戏路径
          </Button>
        </div>
      </div>
    );
  } else if (!list.data) {
    body = (
      <div className="space-y-4 px-8 py-4" aria-busy="true" aria-label="正在加载模组列表">
        {Array.from({ length: 8 }, (_, i) => (
          <div key={i} className="flex items-center gap-4">
            <Skeleton className="size-10 rounded-sm" />
            <div className="flex-1 space-y-2">
              <Skeleton className="h-3.5 w-1/3" />
              <Skeleton className="h-3 w-2/3" />
            </div>
          </div>
        ))}
      </div>
    );
  } else if (items.length === 0) {
    body = (
      <div className="p-14 text-center">
        <p className="text-title3 text-ink">{all.length === 0 ? "还没有装任何模组" : "没找到符合条件的模组"}</p>
        <p className="mt-1.5 text-footnote text-ink-3">{all.length === 0 ? "去「发现新模组」挑几个，或把下载好的压缩包拖进窗口。" : "换个关键词试试，或者去 N 网上找找。"}</p>
        {q && (
          <Button className="mt-5" variant="primary" onClick={() => navigate("search", { tab: "online", search: q })}>
            去 N 网搜「{q}」
          </Button>
        )}
      </div>
    );
  } else if (view === "grid") {
    body = (
      <VirtualGrid
        className="scroll-thin min-h-0 flex-1"
        items={items}
        minColWidth={208}
        gap={24}
        padding={32}
        padTop={8}
        rowHeight={(w) => Math.round(w * 0.625) + 60}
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
        rowHeight={64}
        getKey={(s) => s.suite_key}
        resetKey={resetKey}
        ariaLabel="模组列表"
        header={
          <div className="sticky top-0 z-[1] grid h-9 items-center gap-4 bg-canvas px-8 text-caption font-medium text-ink-3 shadow-hairline [grid-template-columns:var(--lib-cols)]">
            <CheckboxBox
              ariaLabel="全选当前列表"
              checked={items.length > 0 && items.every((s) => sel.has(s.suite_key))}
              indeterminate={sel.size > 0 && !items.every((s) => sel.has(s.suite_key))}
              onChange={(v) => setSel(v ? new Set(items.map((s) => s.suite_key)) : new Set())}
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
        className="relative flex min-h-0 flex-1 flex-col [--lib-cols:18px_minmax(0,1fr)_120px_120px_130px_56px] max-[1439px]:[--lib-cols:18px_minmax(0,1fr)_120px_120px_56px] max-[1279px]:[--lib-cols:18px_minmax(0,1fr)_56px] min-[1600px]:[--lib-cols:18px_minmax(300px,1fr)_minmax(0,1fr)_120px_130px_130px_56px]"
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

function FilterButton({ active, children, ...rest }: { active: boolean; children: ReactNode } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      type="button"
      aria-pressed={active}
      className={cx("press flex h-[34px] items-center gap-1.5 rounded-ctl px-3 text-footnote font-medium transition-colors duration-150", active ? "bg-accent-soft text-accent-ink" : "bg-fill-2 text-ink-2 hover:bg-fill-3 hover:text-ink")}
      {...rest}
    >
      {children}
    </button>
  );
}

function CatChip({ active, onClick, label, count }: { active: boolean; onClick: () => void; label: string; count?: number }) {
  return (
    <button
      type="button"
      aria-pressed={active}
      onClick={onClick}
      className={cx(
        "press inline-flex h-7 shrink-0 items-center gap-1.5 rounded-full px-3 text-footnote transition-colors duration-150",
        active ? "bg-ink font-medium text-canvas" : "text-ink-2 hover:bg-fill-2 hover:text-ink",
      )}
    >
      {label}
      {count != null && <span className={cx("num text-caption", active ? "opacity-70" : "text-ink-4")}>{count}</span>}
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

/** 只把真正需要用户处理的状态做成带颜色的标记；其余信息用灰色文字 */
function ItemFlags({ s, max = 2 }: { s: ModSuite; max?: number }) {
  const chips = statusChips(s).filter((c) => c.tone === "danger" || c.tone === "warning" || c.tone === "accent").slice(0, max);
  return (
    <>
      {chips.map((c) => (
        <Badge key={c.label} size="xs" tone={c.tone === "accent" ? "accent" : c.tone === "warning" ? "warning" : "danger"} title={c.hint}>
          {c.label}
        </Badge>
      ))}
    </>
  );
}

const Row = memo(function Row({ s, checked, selecting, busy, locked, onCheck, onToggle, onOpen, onExplorer }: ItemProps) {
  const off = isOff(s);
  const zh = zhLabel(s);
  return (
    <div
      onDoubleClick={onExplorer}
      className={cx(
        "group grid h-full items-center gap-4 px-8 transition-colors duration-150 [grid-template-columns:var(--lib-cols)]",
        "relative after:absolute after:right-8 after:bottom-0 after:left-[calc(2rem+18px+16px+56px)] after:h-px after:bg-sep",
        checked ? "bg-accent-soft" : "hover:bg-fill",
      )}
    >
      <CheckboxBox ariaLabel={`选择 ${s.display_name}`} checked={checked} onChange={onCheck} className={cx("transition-opacity", selecting || checked ? "opacity-100" : "opacity-0 group-hover:opacity-100 focus-within:opacity-100")} />
      <button type="button" data-row-focus="" onClick={onOpen} className="flex min-w-0 items-center gap-4 rounded-sm text-left" aria-label={`${s.display_name}，${s.parent_disabled ? "随父模组停用" : off ? "已停用" : "已启用"}，查看详情`}>
        <span className={cx("shrink-0 transition-[filter,opacity] duration-200", off && "opacity-45 grayscale")}>
          <ModAvatar suite={s} size="lg" className="!size-10 !rounded-sm" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex min-w-0 items-center gap-2">
            <span className={cx("truncate text-body font-medium", off ? "text-ink-3" : "text-ink")} title={s.display_name}>{s.display_name}</span>
            {s.component_count > 1 && (
              <span className="num shrink-0 text-caption text-ink-4" title={`包含 ${s.component_count} 个组件，已启用 ${s.enabled_count} 个`}>
                {s.enabled_count}/{s.component_count}
              </span>
            )}
            <ItemFlags s={s} />
          </span>
          <span className="mt-0.5 block truncate text-footnote text-ink-3 min-[1600px]:hidden">{s.summary_zh || `作者 ${s.author}`}</span>
          <span className="mt-0.5 hidden truncate text-footnote text-ink-3 min-[1600px]:block">
            {s.author}
            {zh && <span className="text-ink-4"> · {zh.label}</span>}
          </span>
        </span>
      </button>
      <span className={cx("hidden text-footnote leading-snug min-[1600px]:line-clamp-2", s.summary_zh ? "text-ink-2" : "text-ink-4")}>{s.summary_zh || "还没有中文简介"}</span>
      <span className="truncate text-footnote text-ink-2 max-[1279px]:hidden" title={prettyCategory(s.category)}>{prettyCategory(s.category)}</span>
      <span className="num truncate text-footnote text-ink-2 max-[1279px]:hidden">
        {s.installed_version}
        {s.has_base_update && s.latest_version && <span className="text-accent-ink"> → {s.latest_version}</span>}
      </span>
      <span className="num truncate text-right text-footnote text-ink-3 max-[1439px]:hidden">
        {formatBytes(s.disk_bytes)}
        {s.last_load_ms ? <span className={cx(s.last_load_ms > 1000 && "text-warning")}> · {formatMs(s.last_load_ms)}</span> : null}
      </span>
      <span className="flex items-center justify-end">
        <Switch size="sm" checked={s.enabled_state === "enabled"} partial={s.enabled_state === "partial"} busy={busy} disabled={locked} label={`${s.enabled_state === "disabled" ? "启用" : "停用"} ${s.display_name}`} onChange={onToggle} />
      </span>
    </div>
  );
}, sameItem);

const Card = memo(function Card({ s, checked, selecting, busy, locked, onCheck, onToggle, onOpen }: ItemProps) {
  const off = isOff(s);
  const flag = statusChips(s).find((c) => c.tone === "danger" || c.tone === "warning" || c.tone === "accent");
  return (
    <div className="group relative flex h-full flex-col">
      <button
        type="button"
        data-row-focus=""
        onClick={onOpen}
        className={cx("lift relative block aspect-[16/10] w-full overflow-hidden rounded-card bg-fill shadow-card", checked && "ring-2 ring-accent ring-offset-2 ring-offset-canvas")}
        aria-label={`${s.display_name}，${s.parent_disabled ? "随父模组停用" : off ? "已停用" : "已启用"}，查看详情`}
      >
        <span className={cx("block size-full transition-[transform,filter,opacity] duration-500 ease-[var(--ease-soft)] group-hover:scale-[1.03]", off && "opacity-40 grayscale")}>
          <ModAvatar suite={s} cover />
        </span>
      </button>
      <span className={cx("absolute top-2.5 right-2.5 transition-opacity", selecting || checked ? "opacity-100" : "opacity-0 group-hover:opacity-100 focus-within:opacity-100")}>
        <CheckboxBox ariaLabel={`选择 ${s.display_name}`} checked={checked} onChange={onCheck} />
      </span>
      <div className="flex min-h-0 flex-1 items-start gap-3 pt-3">
        <div className="min-w-0 flex-1">
          <p className={cx("truncate text-callout font-medium", off ? "text-ink-3" : "text-ink")} title={s.display_name}>
            {s.display_name}
          </p>
          <p className="mt-0.5 truncate text-footnote text-ink-3">
            {flag ? (
              <span className={cx("font-medium", flag.tone === "danger" ? "text-danger" : flag.tone === "warning" ? "text-warning" : "text-accent-ink")} title={flag.hint}>
                {flag.label}
              </span>
            ) : off ? (
              "已停用"
            ) : (
              <>
                {prettyCategory(s.category)} · <span className="num">v{s.installed_version}</span>
              </>
            )}
          </p>
        </div>
        <Switch size="sm" checked={s.enabled_state === "enabled"} partial={s.enabled_state === "partial"} busy={busy} disabled={locked} label={`${s.enabled_state === "disabled" ? "启用" : "停用"} ${s.display_name}`} onChange={onToggle} />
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
    <div className="material-float absolute bottom-5 left-1/2 z-10 flex w-max max-w-[calc(100%-2rem)] -translate-x-1/2 animate-pop-in flex-wrap items-center gap-1.5 rounded-full py-2 pr-2 pl-5 shadow-float" role="toolbar" aria-label="批量操作">
      <span className="num mr-2 text-callout font-medium">已选 {count} 个</span>
      <Button size="sm" variant="primary" className="rounded-full" icon={<Power className="size-3.5" />} disabled={locked} onClick={onEnable}>
        启用
      </Button>
      <Button size="sm" variant="secondary" className="rounded-full" icon={<PowerOff className="size-3.5" />} disabled={locked} onClick={onDisable}>
        停用
      </Button>
      <div className="relative">
        <Button size="sm" variant="secondary" className="rounded-full" icon={<FolderInput className="size-3.5" />} disabled={locked} onClick={() => setMoveOpen((v) => !v)}>
          移到分类
        </Button>
        <Popover open={moveOpen} onClose={() => setMoveOpen(false)} anchorClass="bottom-full mb-2 right-0" className="w-[220px]">
          <Menu label="移到分类" className="scroll-thin max-h-[280px] overflow-y-auto">
            {categories.map((c) => (
              <MenuItem key={c} onClick={() => (setMoveOpen(false), onMove(c))}>
                {prettyCategory(c)}
              </MenuItem>
            ))}
          </Menu>
        </Popover>
      </div>
      <div className="relative">
        <Button size="sm" variant="secondary" className="rounded-full" icon={<Tags className="size-3.5" />} onClick={() => setTagOpen((v) => !v)}>
          加标签
        </Button>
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
            <Input autoFocus fieldSize="sm" placeholder="比如：必装、测试中" value={tagText} onChange={(e) => setTagText(e.target.value)} aria-label="标签名" />
            <Button size="sm" variant="primary" type="submit">
              添加
            </Button>
          </form>
        </Popover>
      </div>
      <Button size="sm" variant="danger-ghost" className="rounded-full" icon={<Trash2 className="size-3.5" />} disabled={locked} onClick={onUninstall}>
        卸载
      </Button>
      <Button size="sm" variant="ghost" className="rounded-full" aria-label="取消选择" onClick={onClear}>
        <X className="size-4" />
        <span className="sr-only">取消选择</span>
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
        <ModalIcon>
          <FolderPlus className="size-4" />
        </ModalIcon>
      }
      title="新建分类文件夹"
      subtitle="只是用来整理，不影响模组加载"
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" loading={saving} disabled={!name.trim()} onClick={create}>
            创建
          </Button>
        </>
      }
    >
      <Field label="分类名称" hint="前面加 [序号] 可以控制排序，比如 [2]NPC扩充、[3]家具装饰">
        <Input autoFocus value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Enter" && name.trim() && create()} />
      </Field>
    </Modal>
  );
}

