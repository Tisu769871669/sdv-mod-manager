// 方向 A · 我的模组（虚拟滚动列表）
import { useDeferredValue, useMemo, useState } from "react";
import { ChevronRight, Power, PowerOff, Search, Trash2, X } from "lucide-react";
import type { ModSuite } from "../../lib/ipc-types";
import { useApp, useIntent } from "../../lib/app-context";
import { cx, formatBytes, formatNumber } from "../../lib/format";
import { useModActions } from "../../components/DisableImpactModal";
import { ModAvatar } from "../../components/ModAvatar";
import { NBtn, NSwitch, Segmented, Skeleton, Tag } from "../kit";
import { BUCKET_LABEL, bucketCounts, filterSuites, prettyCategory, useAllSuites, type Bucket } from "../model";
import { VirtualList } from "../Virtual";
import { statusChips, zhLabel } from "../words";

export function LibraryA() {
  const { openSuite, gameRunning, overview } = useApp();
  const { toggle, uninstall, pending } = useModActions();
  const list = useAllSuites();
  const [bucket, setBucket] = useState<Bucket>("all");
  const [category, setCategory] = useState<string | null>(null);
  const [query, setQuery] = useState("");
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
  const cats = overview?.categories ?? [];
  const selected = all.filter((s) => sel.has(s.suite_key));

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="shrink-0 space-y-3 px-6 pb-3">
        <div className="flex flex-wrap items-end gap-3">
          <div>
            <h1 className="text-[24px] font-bold tracking-tight">我的模组</h1>
            <p className="text-[13px] text-n-text-3">
              共 {formatNumber(counts.all)} 个 · {formatNumber(counts.enabled)} 个启用中
            </p>
          </div>
          <div className="flex-1" />
          <label className="relative flex h-11 w-full max-w-[380px] items-center">
            <Search className="pointer-events-none absolute left-3.5 size-4 text-n-text-3" />
            <input
              data-mod-search
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="搜名称 / 作者 / 拼音首字母，如 sve、lc"
              aria-label="搜索我的模组"
              className="h-full w-full rounded-full border border-n-line bg-n-surface pr-9 pl-10 text-[14px] text-n-text shadow-[var(--n-shadow-1)] placeholder:text-n-text-4 focus:border-n-accent focus:outline-none"
            />
            {query && (
              <button type="button" aria-label="清空搜索" onClick={() => setQuery("")} className="absolute right-3 rounded-full p-0.5 text-n-text-3 hover:text-n-text">
                <X className="size-4" />
              </button>
            )}
          </label>
        </div>
        <div className="flex flex-wrap items-center gap-3">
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
        </div>
        <div className="scroll-thin -mx-1 flex gap-2 overflow-x-auto px-1 pb-1" role="group" aria-label="按分类筛选">
          <CatChip active={!category} onClick={() => setCategory(null)} label="全部分类" />
          {cats.map((c) => (
            <CatChip key={c.name} active={category === c.name} onClick={() => setCategory(category === c.name ? null : c.name)} label={prettyCategory(c.name)} count={c.total} dot={c.issues > 0} />
          ))}
        </div>
      </div>

      <div className="relative mx-6 mb-6 flex min-h-0 flex-1 flex-col overflow-hidden rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface shadow-[var(--n-shadow-1)]">
        {list.error && !list.data ? (
          <div className="p-10 text-center">
            <p className="text-[16px] font-semibold">模组列表没读出来</p>
            <p className="mt-1 text-[13px] text-n-text-3">可能是 Mods 文件夹路径不对，或者文件被占用。</p>
            <NBtn className="mt-4" variant="primary" onClick={list.reload}>
              再试一次
            </NBtn>
          </div>
        ) : !list.data ? (
          <div className="space-y-3 p-5">
            {Array.from({ length: 8 }, (_, i) => (
              <div key={i} className="flex items-center gap-4">
                <Skeleton className="size-12 rounded-[12px]" />
                <div className="flex-1 space-y-2">
                  <Skeleton className="h-4 w-1/3" />
                  <Skeleton className="h-3 w-2/3" />
                </div>
              </div>
            ))}
          </div>
        ) : items.length === 0 ? (
          <div className="p-12 text-center">
            <p className="text-[16px] font-semibold">没找到符合条件的模组</p>
            <p className="mt-1 text-[13px] text-n-text-3">换个关键词，或者去「发现新模组」里找找看。</p>
          </div>
        ) : (
          <VirtualList
            className="scroll-thin min-h-0 flex-1"
            items={items}
            rowHeight={78}
            getKey={(s) => s.suite_key}
            resetKey={`${bucket}|${category}|${q}`}
            ariaLabel="模组列表"
            renderRow={(s) => (
              <RowA
                s={s}
                checked={sel.has(s.suite_key)}
                selecting={sel.size > 0}
                busy={pending.has(s.suite_key)}
                locked={gameRunning}
                onCheck={(v) =>
                  setSel((p) => {
                    const n = new Set(p);
                    if (v) n.add(s.suite_key);
                    else n.delete(s.suite_key);
                    return n;
                  })
                }
                onToggle={(v) => toggle({ target_type: "suite", targets: [s.suite_key], enable: v, label: s.display_name })}
                onOpen={() => openSuite(s.suite_key)}
              />
            )}
          />
        )}
        {sel.size > 0 && (
          <div className="absolute inset-x-4 bottom-4 flex animate-pop-in items-center gap-2 rounded-[16px] border border-n-line-strong bg-n-raised px-4 py-2.5 shadow-[var(--n-shadow-2)]">
            <span className="text-[13.5px] font-semibold">已选 {sel.size} 个</span>
            <span className="flex-1" />
            <NBtn size="sm" variant="primary" icon={<Power className="size-3.5" />} disabled={gameRunning} onClick={() => toggle({ target_type: "suite", targets: [...sel], enable: true, label: `${sel.size} 个模组` }).then((ok) => ok && setSel(new Set()))}>
              启用
            </NBtn>
            <NBtn size="sm" icon={<PowerOff className="size-3.5" />} disabled={gameRunning} onClick={() => toggle({ target_type: "suite", targets: [...sel], enable: false, label: `${sel.size} 个模组` }).then((ok) => ok && setSel(new Set()))}>
              停用
            </NBtn>
            <NBtn size="sm" variant="ghost" className="text-n-danger" icon={<Trash2 className="size-3.5" />} disabled={gameRunning} onClick={() => uninstall(selected).then((ok) => ok && setSel(new Set()))}>
              卸载
            </NBtn>
            <NBtn size="sm" variant="ghost" icon={<X className="size-3.5" />} onClick={() => setSel(new Set())}>
              取消
            </NBtn>
          </div>
        )}
      </div>
    </div>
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

function RowA({
  s,
  checked,
  selecting,
  busy,
  locked,
  onCheck,
  onToggle,
  onOpen,
}: {
  s: ModSuite;
  checked: boolean;
  selecting: boolean;
  busy: boolean;
  locked: boolean;
  onCheck: (v: boolean) => void;
  onToggle: (v: boolean) => void;
  onOpen: () => void;
}) {
  const off = s.enabled_state === "disabled";
  const zh = zhLabel(s);
  const chips = statusChips(s);
  return (
    <div
      className={cx(
        "group flex h-full items-center gap-4 border-b border-n-line/70 px-5 transition-colors",
        checked ? "bg-n-accent-soft" : "hover:bg-n-bg/70",
      )}
    >
      <input
        type="checkbox"
        aria-label={`选择 ${s.display_name}`}
        checked={checked}
        onChange={(e) => onCheck(e.target.checked)}
        className={cx("size-4 shrink-0 accent-[var(--n-accent)] transition-opacity", selecting || checked ? "opacity-100" : "opacity-0 group-hover:opacity-100 focus:opacity-100")}
      />
      <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 items-center gap-4 text-left" aria-label={`查看 ${s.display_name} 详情`}>
        <span className={cx("relative shrink-0", off && "opacity-50 grayscale")}>
          <ModAvatar suite={s} size="lg" className="!size-12 !rounded-[12px]" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex min-w-0 items-center gap-2">
            <span className={cx("truncate text-[15px] font-semibold", off ? "text-n-text-3" : "text-n-text")}>{s.display_name}</span>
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
          </span>
          <span className="mt-1 block truncate text-[13px] text-n-text-3">
            {s.summary_zh || `${s.author} · ${prettyCategory(s.category)}`}
          </span>
        </span>
      </button>
      <span className="hidden w-[150px] shrink-0 text-right text-[12.5px] text-n-text-3 xl:block">
        <span className="block truncate">{prettyCategory(s.category)}</span>
        <span className="num">v{s.installed_version} · {formatBytes(s.disk_bytes)}</span>
      </span>
      <NSwitch
        checked={s.enabled_state === "enabled"}
        partial={s.enabled_state === "partial"}
        busy={busy}
        disabled={locked}
        label={`${off ? "启用" : "停用"} ${s.display_name}`}
        onChange={(v) => onToggle(s.enabled_state === "partial" ? true : v)}
      />
      <ChevronRight className="size-4 shrink-0 text-n-text-4" aria-hidden />
    </div>
  );
}
