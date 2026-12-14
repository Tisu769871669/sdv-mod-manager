// 方向 B · 我的模组：封面网格（默认）/ 紧凑列表，均为虚拟滚动
import { useDeferredValue, useMemo, useState } from "react";
import { LayoutGrid, List, Power, PowerOff, Search, Trash2, X } from "lucide-react";
import type { ModSuite } from "../../lib/ipc-types";
import { useApp, useIntent } from "../../lib/app-context";
import { cx, formatBytes, formatNumber } from "../../lib/format";
import { useModActions } from "../../components/DisableImpactModal";
import { ModAvatar } from "../../components/ModAvatar";
import { NBtn, NSwitch, Segmented, Skeleton, Tag } from "../kit";
import { BUCKET_LABEL, bucketCounts, filterSuites, prettyCategory, useAllSuites, type Bucket } from "../model";
import { VirtualGrid, VirtualList } from "../Virtual";
import { statusChips, zhLabel } from "../words";

export function LibraryB() {
  const { openSuite, gameRunning, overview } = useApp();
  const { toggle, uninstall, pending } = useModActions();
  const list = useAllSuites();
  const [bucket, setBucket] = useState<Bucket>("all");
  const [category, setCategory] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [mode, setMode] = useState<"grid" | "list">("grid");
  const [sel, setSel] = useState<Set<string>>(new Set());
  const q = useDeferredValue(query);

  useIntent("library", (i) => {
    if (i.bucket) setBucket(i.bucket === "direct_cn" ? "issues" : (i.bucket as Bucket));
    setCategory(i.category ?? null);
    if (i.search != null) setQuery(i.search);
  });

  const all = list.data?.items ?? [];
  const counts = useMemo(() => bucketCounts(all), [all]);
  const items = useMemo(() => filterSuites(all, bucket, category, q), [all, bucket, category, q]);
  const selected = all.filter((s) => sel.has(s.suite_key));
  const onCheck = (s: ModSuite, v: boolean) =>
    setSel((p) => {
      const n = new Set(p);
      if (v) n.add(s.suite_key);
      else n.delete(s.suite_key);
      return n;
    });
  const onToggle = (s: ModSuite, v: boolean) => toggle({ target_type: "suite", targets: [s.suite_key], enable: s.enabled_state === "partial" ? true : v, label: s.display_name });

  const toolbar = (
    <div className="sticky top-0 z-10 border-b border-n-line bg-n-bg/90 px-8 pt-6 pb-4 backdrop-blur-xl">
      <div className="flex flex-wrap items-center gap-4">
        <h1 className="text-[26px] font-bold tracking-[-0.01em]">我的模组</h1>
        <span className="num text-[14px] text-n-text-3">
          {formatNumber(items.length)}
          {items.length !== counts.all && ` / ${formatNumber(counts.all)}`}
        </span>
        <div className="flex-1" />
        <label className="relative flex h-10 w-[360px] items-center max-[1180px]:w-[260px]">
          <Search className="pointer-events-none absolute left-3 size-4 text-n-text-3" />
          <input
            data-mod-search
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="名称、作者、拼音首字母（如 sve）"
            aria-label="搜索我的模组"
            className="h-full w-full rounded-[10px] border border-n-line bg-n-surface pr-9 pl-9 text-[14px] text-n-text placeholder:text-n-text-4 focus:border-n-accent focus:outline-none"
          />
          {query && (
            <button type="button" aria-label="清空搜索" onClick={() => setQuery("")} className="absolute right-2.5 text-n-text-3 hover:text-n-text">
              <X className="size-4" />
            </button>
          )}
        </label>
        <div className="flex rounded-[10px] border border-n-line bg-n-surface p-0.5" role="radiogroup" aria-label="显示方式">
          {(["grid", "list"] as const).map((v) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={mode === v}
              aria-label={v === "grid" ? "封面网格" : "紧凑列表"}
              onClick={() => setMode(v)}
              className={cx("grid size-9 place-items-center rounded-[8px]", mode === v ? "bg-n-sunk text-n-text" : "text-n-text-3 hover:text-n-text")}
            >
              {v === "grid" ? <LayoutGrid className="size-4" /> : <List className="size-4" />}
            </button>
          ))}
        </div>
      </div>
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <Segmented
          ariaLabel="按状态筛选"
          value={bucket}
          onChange={setBucket}
          items={(Object.keys(BUCKET_LABEL) as Bucket[]).map((b) => ({
            value: b,
            label: BUCKET_LABEL[b],
            count: counts[b],
            tone: b === "issues" ? "danger" : b === "updatable" ? "info" : undefined,
          }))}
        />
        <select
          aria-label="按分类筛选"
          value={category ?? ""}
          onChange={(e) => setCategory(e.target.value || null)}
          className="h-10 rounded-[10px] border border-n-line bg-n-surface px-3 text-[13.5px] text-n-text"
        >
          <option value="">全部分类</option>
          {(overview?.categories ?? []).map((c) => (
            <option key={c.name} value={c.name}>
              {prettyCategory(c.name)}（{c.total}）
            </option>
          ))}
        </select>
      </div>
    </div>
  );

  const body = list.error && !list.data ? (
    <div className="p-16 text-center">
      <p className="text-[17px] font-semibold">模组列表没读出来</p>
      <p className="mt-1 text-[13.5px] text-n-text-3">可能是 Mods 文件夹路径不对，或文件被占用。</p>
      <NBtn className="mt-5" variant="primary" onClick={list.reload}>
        再试一次
      </NBtn>
    </div>
  ) : null;

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      {body ? (
        <>
          {toolbar}
          {body}
        </>
      ) : !list.data ? (
        <>
          {toolbar}
          <div className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-4 p-8">
            {Array.from({ length: 12 }, (_, i) => (
              <Skeleton key={i} className="aspect-[4/3.6] rounded-[var(--n-radius-lg)]" />
            ))}
          </div>
        </>
      ) : items.length === 0 ? (
        <>
          {toolbar}
          <div className="p-16 text-center">
            <p className="text-[17px] font-semibold">没有符合条件的模组</p>
            <p className="mt-1 text-[13.5px] text-n-text-3">换个关键词，或者去「发现」里找找新模组。</p>
          </div>
        </>
      ) : mode === "grid" ? (
        <VirtualGrid
          className="scroll-thin min-h-0 flex-1"
          header={toolbar}
          items={items}
          minColWidth={236}
          gap={18}
          padding={32}
          rowHeight={(w) => Math.round(w * 0.5625) + 92}
          getKey={(s) => s.suite_key}
          resetKey={`${bucket}|${category}|${q}`}
          ariaLabel="模组列表"
          renderCell={(s) => (
            <CardB s={s} checked={sel.has(s.suite_key)} selecting={sel.size > 0} busy={pending.has(s.suite_key)} locked={gameRunning} onCheck={(v) => onCheck(s, v)} onToggle={(v) => onToggle(s, v)} onOpen={() => openSuite(s.suite_key)} />
          )}
        />
      ) : (
        <VirtualList
          className="scroll-thin min-h-0 flex-1"
          header={toolbar}
          items={items}
          rowHeight={60}
          getKey={(s) => s.suite_key}
          resetKey={`${bucket}|${category}|${q}`}
          ariaLabel="模组列表"
          renderRow={(s) => (
            <RowB s={s} checked={sel.has(s.suite_key)} busy={pending.has(s.suite_key)} locked={gameRunning} onCheck={(v) => onCheck(s, v)} onToggle={(v) => onToggle(s, v)} onOpen={() => openSuite(s.suite_key)} />
          )}
        />
      )}

      {sel.size > 0 && (
        <div className="absolute bottom-6 left-1/2 z-20 flex -translate-x-1/2 animate-pop-in items-center gap-2 rounded-full border border-n-line-strong bg-n-raised py-2 pr-2 pl-5 shadow-[var(--n-shadow-2)]">
          <span className="pr-2 text-[13.5px] font-semibold">已选 {sel.size}</span>
          <NBtn size="sm" variant="primary" className="!rounded-full" icon={<Power className="size-3.5" />} disabled={gameRunning} onClick={() => toggle({ target_type: "suite", targets: [...sel], enable: true, label: `${sel.size} 个模组` }).then((ok) => ok && setSel(new Set()))}>
            启用
          </NBtn>
          <NBtn size="sm" className="!rounded-full" icon={<PowerOff className="size-3.5" />} disabled={gameRunning} onClick={() => toggle({ target_type: "suite", targets: [...sel], enable: false, label: `${sel.size} 个模组` }).then((ok) => ok && setSel(new Set()))}>
            停用
          </NBtn>
          <NBtn size="sm" variant="ghost" className="!rounded-full text-n-danger" icon={<Trash2 className="size-3.5" />} disabled={gameRunning} onClick={() => uninstall(selected).then((ok) => ok && setSel(new Set()))}>
            卸载
          </NBtn>
          <button type="button" aria-label="取消选择" onClick={() => setSel(new Set())} className="grid size-8 place-items-center rounded-full text-n-text-3 hover:bg-n-sunk hover:text-n-text">
            <X className="size-4" />
          </button>
        </div>
      )}
    </div>
  );
}

interface ItemProps {
  s: ModSuite;
  checked: boolean;
  selecting?: boolean;
  busy: boolean;
  locked: boolean;
  onCheck: (v: boolean) => void;
  onToggle: (v: boolean) => void;
  onOpen: () => void;
}

function CardB({ s, checked, selecting, busy, locked, onCheck, onToggle, onOpen }: ItemProps) {
  const off = s.enabled_state === "disabled";
  const chips = statusChips(s);
  const zh = zhLabel(s);
  return (
    <div
      className={cx(
        "group relative flex h-full flex-col overflow-hidden rounded-[var(--n-radius-lg)] border bg-n-surface transition-[border-color,transform,box-shadow] duration-200 hover:-translate-y-0.5 hover:shadow-[var(--n-shadow-2)]",
        checked ? "border-n-accent ring-1 ring-n-accent" : "border-n-line hover:border-n-line-strong",
      )}
    >
      <button type="button" onClick={onOpen} className="relative block aspect-[16/9] w-full overflow-hidden bg-n-sunk text-left" aria-label={`查看 ${s.display_name} 详情`}>
        <span className={cx("block size-full transition-[filter,transform] duration-500 group-hover:scale-[1.03]", off && "opacity-45 grayscale")}>
          <ModAvatar suite={s} cover />
        </span>
        <span className="absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-black/55 to-transparent" />
        {chips.length > 0 && (
          <span className="absolute top-2.5 left-2.5 flex max-w-[85%] flex-wrap gap-1">
            {chips.slice(0, 2).map((c) => (
              <span
                key={c.label}
                title={c.hint}
                className={cx(
                  "rounded-full px-2 py-0.5 text-[11.5px] font-semibold backdrop-blur-md",
                  c.tone === "danger" ? "bg-[#e5484d]/90 text-white" : c.tone === "warn" ? "bg-[#f2b64c]/95 text-[#2a1d05]" : c.tone === "info" ? "bg-[#2f6fd6]/90 text-white" : "bg-black/55 text-white",
                )}
              >
                {c.label}
              </span>
            ))}
          </span>
        )}
        {off && <span className="absolute right-2.5 bottom-2.5 rounded-full bg-black/60 px-2 py-0.5 text-[11.5px] font-semibold text-white">已停用</span>}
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
          <p className="mt-0.5 truncate text-[12.5px] text-n-text-3">
            {s.author} · {prettyCategory(s.category)}
          </p>
          <div className="mt-2 flex items-center gap-1.5">
            {zh && (
              <Tag tone={zh.tone} title={zh.hint}>
                {zh.label}
              </Tag>
            )}
            <span className="num truncate text-[11.5px] text-n-text-4">v{s.installed_version}</span>
          </div>
        </div>
        <NSwitch size="sm" checked={s.enabled_state === "enabled"} partial={s.enabled_state === "partial"} busy={busy} disabled={locked} label={`${off ? "启用" : "停用"} ${s.display_name}`} onChange={onToggle} />
      </div>
    </div>
  );
}

function RowB({ s, checked, busy, locked, onCheck, onToggle, onOpen }: ItemProps) {
  const off = s.enabled_state === "disabled";
  const chips = statusChips(s);
  const zh = zhLabel(s);
  return (
    <div className={cx("group flex h-full items-center gap-4 border-b border-n-line px-8 transition-colors", checked ? "bg-n-accent-soft" : "hover:bg-n-surface")}>
      <input type="checkbox" aria-label={`选择 ${s.display_name}`} checked={checked} onChange={(e) => onCheck(e.target.checked)} className="size-4 accent-[var(--n-accent)]" />
      <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 items-center gap-3.5 text-left" aria-label={`查看 ${s.display_name} 详情`}>
        <span className={cx("h-10 w-[64px] shrink-0 overflow-hidden rounded-[7px] bg-n-sunk", off && "opacity-45 grayscale")}>
          <ModAvatar suite={s} cover />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2">
            <span className={cx("truncate text-[14px] font-semibold", off && "text-n-text-3")}>{s.display_name}</span>
            {chips.slice(0, 2).map((c) => (
              <Tag key={c.label} tone={c.tone} title={c.hint}>
                {c.label}
              </Tag>
            ))}
          </span>
          <span className="block truncate text-[12.5px] text-n-text-3">{s.summary_zh || s.author}</span>
        </span>
      </button>
      <span className="hidden w-[120px] shrink-0 truncate text-[12.5px] text-n-text-3 lg:block">{prettyCategory(s.category)}</span>
      <span className="hidden w-[84px] shrink-0 xl:block">{zh && <Tag tone={zh.tone}>{zh.label}</Tag>}</span>
      <span className="num hidden w-[120px] shrink-0 text-right text-[12px] text-n-text-3 xl:block">
        v{s.installed_version} · {formatBytes(s.disk_bytes)}
      </span>
      <NSwitch size="sm" checked={s.enabled_state === "enabled"} partial={s.enabled_state === "partial"} busy={busy} disabled={locked} label={`${off ? "启用" : "停用"} ${s.display_name}`} onChange={onToggle} />
    </div>
  );
}
