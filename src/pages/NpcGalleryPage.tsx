// 角色图鉴：当前模组组合里识别到的所有角色（原版 + 模组新增），每人一张卡片。
// 卡片网格用 VirtualGrid 虚拟滚动，头像只在卡片渲染出来时才按批读取（src/lib/npc-images.ts）。
import { memo, useDeferredValue, useMemo, useState } from "react";
import { RefreshCw, Sparkles, TriangleAlert, X } from "lucide-react";
import type { NpcLookNpcSummary, NpcSummaryCard } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatNumber } from "../lib/format";
import { clearNpcImages } from "../lib/npc-images";
import { BACKSTAGE, countsLine, isBeautified, npcNames, shortSource } from "../lib/npc-words";
import { NpcFace } from "../components/NpcFace";
import { NpcDetailDrawer } from "../components/NpcDetailDrawer";
import { LookBadge, NpcLookBulkActions, NpcLookCleanedNote, NpcLookStatusBar, useLookSummary } from "../components/NpcLook";
import { customLookName, lookSwitchable } from "../lib/npc-look-words";
import { Button, ErrorState, IconButton, SearchBox, Segmented, Skeleton, Switch } from "../components/ui";
import { VirtualGrid } from "../next/Virtual";
import { initials } from "../next/search";

type Kind = "all" | "vanilla" | "mod" | "beautified" | "lookable" | "conflict";
const KIND_LABEL: Record<Kind, string> = { all: "全部", vanilla: "原版", mod: "模组新增", beautified: "被美化过", lookable: "能换装", conflict: "有冲突" };
const SHOW_OFF_KEY = "sdv.npcs.showDisabled";
const SHOW_BACKSTAGE_KEY = "sdv.npcs.showBackstage";

interface Entry {
  c: NpcSummaryCard;
  hay: string;
  ini: string;
  beautified: boolean;
  source: string | null;
  /** 能换装时的换装汇总 */
  look: NpcLookNpcSummary | null;
  /** 自定义过外观时，现在用的那一套 */
  custom: string | null;
}

function matches(e: Entry, q: string) {
  return q.split(/\s+/).every((t) => e.hay.includes(t) || (/^[a-z]+$/.test(t) && t.length >= 2 && e.ini.includes(t)));
}

export default function NpcGalleryPage() {
  const { version } = useApp();
  const list = useAsync(() => api.listNpcs(), [version]);
  const looks = useLookSummary();
  const lookMap = useMemo(() => {
    const m = new Map<string, NpcLookNpcSummary>();
    for (const it of looks.data?.items ?? []) if (lookSwitchable(it)) m.set(it.npc_id.toLowerCase(), it);
    return m;
  }, [looks.data]);
  const [kind, setKind] = useState<Kind>("all");
  const [source, setSource] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showOff, setShowOffState] = useState(() => localStorage.getItem(SHOW_OFF_KEY) === "1");
  const [showBackstage, setShowBackstageState] = useState(() => localStorage.getItem(SHOW_BACKSTAGE_KEY) === "1");
  const [openId, setOpenId] = useState<string | null>(null);
  const q = useDeferredValue(query.trim().toLowerCase());

  useIntent("npcs", (i) => {
    if (i.search != null) setQuery(i.search);
  });

  const setShowOff = (v: boolean) => {
    setShowOffState(v);
    localStorage.setItem(SHOW_OFF_KEY, v ? "1" : "0");
  };
  const setShowBackstage = (v: boolean) => {
    setShowBackstageState(v);
    localStorage.setItem(SHOW_BACKSTAGE_KEY, v ? "1" : "0");
  };

  const entries = useMemo<Entry[]>(
    () =>
      (list.data?.items ?? []).map((c) => {
        const look = lookMap.get(c.id.toLowerCase()) ?? null;
        return {
          c,
          hay: [c.display_name, c.name_en, c.name_zh ?? "", c.id].join("\u0001").toLowerCase(),
          ini: initials(`${c.name_zh ?? ""} ${c.name_en}`),
          beautified: isBeautified(c),
          source: c.source === "vanilla" ? null : c.source_suite_key,
          look,
          custom: look ? customLookName(look) : null,
        };
      }),
    [list.data, lookMap],
  );
  // 「显示已停用模组」关掉时，只由已停用模组新增的角色不出现
  const visible = useMemo(() => (showOff ? entries : entries.filter((e) => e.c.source_enabled)), [entries, showOff]);
  // 剧情 / 幕后角色单独成组：默认不显示，各项计数（总人数、模组新增…）都不含它们
  const regular = useMemo(() => visible.filter((e) => !e.c.backstage_kind), [visible]);
  const backstageCount = visible.length - regular.length;
  const pool = showBackstage ? visible : regular;
  const stats = useMemo(() => {
    const vanilla = regular.filter((e) => e.c.source === "vanilla").length;
    return {
      all: regular.length,
      vanilla,
      mod: regular.length - vanilla,
      beautified: regular.filter((e) => e.beautified).length,
      lookable: regular.filter((e) => e.look).length,
      conflict: regular.filter((e) => e.c.has_conflict).length,
      offSources: entries.filter((e) => !e.c.source_enabled && !e.c.backstage_kind).length,
    };
  }, [regular, entries]);
  const sources = useMemo(() => {
    const m = new Map<string, { key: string; name: string; full: string; n: number; enabled: boolean }>();
    for (const e of pool) {
      if (!e.source) continue;
      const cur = m.get(e.source);
      if (cur) cur.n++;
      else m.set(e.source, { key: e.source, name: shortSource(e.c.source_suite_name), full: e.c.source_suite_name ?? "", n: 1, enabled: e.c.source_enabled });
    }
    return [...m.values()].sort((a, b) => b.n - a.n || a.name.localeCompare(b.name, "zh-Hans-CN"));
  }, [pool]);
  const items = useMemo(() => {
    let r = pool;
    if (kind === "vanilla") r = r.filter((e) => e.c.source === "vanilla");
    else if (kind === "mod") r = r.filter((e) => e.c.source !== "vanilla");
    else if (kind === "beautified") r = r.filter((e) => e.beautified);
    else if (kind === "lookable") r = r.filter((e) => e.look);
    else if (kind === "conflict") r = r.filter((e) => e.c.has_conflict);
    if (source) r = r.filter((e) => e.source === source);
    if (q) r = r.filter((e) => matches(e, q));
    return r;
  }, [pool, kind, source, q]);
  const filtered = kind !== "all" || !!source || !!q;
  const resetKey = `${kind}|${source}|${q}|${showOff}|${showBackstage}`;

  const reload = () => {
    clearNpcImages();
    list.reload();
    looks.reload();
  };

  const header = (
    <div className="space-y-3.5 px-8 pt-[calc(var(--bar-h)+12px)] pb-3">
      <div className="flex flex-wrap items-end gap-x-4 gap-y-3">
        <div className="mr-auto min-w-0">
          <h1 className="text-title1 text-ink">角色图鉴</h1>
          <p className="num mt-1 text-footnote text-ink-3" data-testid="npc-stats">
            {list.data ? (
              <>
                共 {formatNumber(stats.all)} 人 · 原版 {formatNumber(stats.vanilla)} · 模组新增 {formatNumber(stats.mod)} ·{" "}
                <span className={cx(stats.conflict > 0 && "font-medium text-danger")}>有冲突 {formatNumber(stats.conflict)}</span>
              </>
            ) : (
              "正在识别当前模组里的角色…"
            )}
          </p>
        </div>
        <SearchBox size="lg" className="w-full max-w-[320px] min-w-[200px] flex-1" value={query} onChange={setQuery} placeholder="搜中文名、英文名或拼音首字母" ariaLabel="搜索角色" />
        <div className="flex shrink-0 items-center gap-1.5">
          <NpcLookBulkActions summary={looks.data ?? null} />
          <IconButton label="重新识别角色" onClick={reload} disabled={list.loading}>
            <RefreshCw className={cx("size-4", list.loading && list.data && "animate-spin")} />
          </IconButton>
        </div>
      </div>
      <NpcLookStatusBar summary={looks.data ?? null} />
      <NpcLookCleanedNote />
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2.5">
        <Segmented
          ariaLabel="按角色类型筛选"
          value={kind}
          onChange={setKind}
          items={(Object.keys(KIND_LABEL) as Kind[]).filter((k) => k !== "lookable" || lookMap.size > 0 || kind === "lookable").map((k) => ({
            value: k,
            label: KIND_LABEL[k],
            count: list.data ? stats[k] : undefined,
            tone: k === "conflict" ? "danger" : undefined,
          }))}
        />
        <label className="flex shrink-0 cursor-pointer items-center gap-2 text-footnote text-ink-2" title="显示只由已停用模组新增的角色；详情里也会列出已停用的模组">
          <Switch size="sm" checked={showOff} onChange={setShowOff} label="显示已停用模组" />
          <span className="whitespace-nowrap">显示已停用模组</span>
          {stats.offSources > 0 && <span className="num text-caption text-ink-4">+{stats.offSources}</span>}
        </label>
        {backstageCount > 0 && (
          <label className="flex shrink-0 cursor-pointer items-center gap-2 text-footnote text-ink-2" title="只在剧情里出场、或模组在幕后用的角色（不能交朋友、名字是占位）。默认不显示，也不算进上面的人数">
            <Switch size="sm" checked={showBackstage} onChange={setShowBackstage} label="显示剧情/幕后角色" />
            <span className="whitespace-nowrap">
              显示剧情/幕后角色<span className="num">（{formatNumber(backstageCount)}）</span>
            </span>
          </label>
        )}
        {filtered && (
          <button
            type="button"
            onClick={() => {
              setKind("all");
              setSource(null);
              setQuery("");
            }}
            className="flex h-8 shrink-0 items-center gap-1 rounded-full px-2.5 text-footnote font-medium whitespace-nowrap text-accent-ink hover:bg-accent-soft"
          >
            <X className="size-3.5" />
            清除筛选（{formatNumber(items.length)} 人）
          </button>
        )}
      </div>
      {sources.length > 0 && (
        <div className="scroll-thin -mx-1 flex min-w-0 gap-1.5 overflow-x-auto px-1 pb-1" role="group" aria-label="按来源模组筛选">
          <SourceChip active={!source} onClick={() => setSource(null)} label="全部来源" />
          {sources.map((s) => (
            <SourceChip key={s.key} active={source === s.key} onClick={() => setSource(source === s.key ? null : s.key)} label={s.name} title={s.full} count={s.n} off={!s.enabled} />
          ))}
        </div>
      )}
    </div>
  );

  let body;
  if (list.error && !list.data) {
    body = <ErrorState error={list.error} title="角色没识别出来" onRetry={reload} />;
  } else if (!list.data) {
    body = (
      <div className="grid grid-cols-[repeat(auto-fill,minmax(168px,1fr))] gap-4 px-8 pt-2" aria-busy="true" aria-label="正在识别角色">
        {Array.from({ length: 10 }, (_, i) => (
          <div key={i} className="space-y-2">
            <Skeleton className="aspect-square w-full rounded-card" />
            <Skeleton className="h-3.5 w-2/3" />
            <Skeleton className="h-3 w-1/2" />
          </div>
        ))}
      </div>
    );
  } else if (items.length === 0) {
    body = (
      <div className="p-14 text-center">
        <p className="text-title3 text-ink">{pool.length === 0 ? "还没识别到角色" : "没有符合条件的角色"}</p>
        <p className="mt-1.5 text-footnote text-ink-3">
          {pool.length === 0
            ? "确认一下设置里的游戏文件夹，或者装几个人物模组再来看看。"
            : kind === "conflict"
              ? "太好了，没有模组在抢同一个角色。"
              : kind === "lookable"
                ? "同一个角色装了两套以上的立绘或行走图美化，才能换装。"
                : "换个关键词或筛选条件试试。"}
        </p>
        {filtered && (
          <Button className="mt-5" variant="secondary" onClick={() => (setKind("all"), setSource(null), setQuery(""))}>
            看全部角色
          </Button>
        )}
      </div>
    );
  } else {
    body = (
      <VirtualGrid
        className="scroll-thin min-h-0 flex-1"
        items={items}
        minColWidth={164}
        gap={16}
        padding={32}
        padTop={6}
        rowHeight={(w) => Math.round(w) + 96}
        getKey={(e) => e.c.id}
        resetKey={resetKey}
        ariaLabel="角色列表"
        renderCell={(e) => <NpcCard e={e} onOpen={setOpenId} />}
      />
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col" data-testid="npc-gallery">
      {header}
      {body}
      <NpcDetailDrawer npcId={openId} onClose={() => setOpenId(null)} showDisabled={showOff} />
    </div>
  );
}

function SourceChip({ active, onClick, label, count, title, off }: { active: boolean; onClick: () => void; label: string; count?: number; title?: string; off?: boolean }) {
  return (
    <button
      type="button"
      aria-pressed={active}
      onClick={onClick}
      title={off ? `${title || label}（已停用）` : title || undefined}
      className={cx(
        "press inline-flex h-7 max-w-[240px] shrink-0 items-center gap-1.5 rounded-full px-3 text-footnote transition-colors duration-150",
        active ? "bg-ink font-medium text-canvas" : cx("hover:bg-fill-2 hover:text-ink", off ? "text-ink-4" : "text-ink-2"),
      )}
    >
      <span className="min-w-0 truncate">{label}</span>
      {count != null && <span className={cx("num shrink-0 text-caption", active ? "opacity-70" : "text-ink-4")}>{count}</span>}
    </button>
  );
}

const NpcCard = memo(function NpcCard({ e, onOpen }: { e: Entry; onOpen: (id: string) => void }) {
  const { c, beautified } = e;
  const names = npcNames(c);
  const off = !c.source_enabled;
  const line = countsLine(c.counts);
  const src = c.source === "vanilla" ? "原版" : `来自「${shortSource(c.source_suite_name)}」`;
  const backstage = c.backstage_kind ? BACKSTAGE[c.backstage_kind] : null;
  return (
    <button
      type="button"
      data-row-focus=""
      onClick={() => onOpen(c.id)}
      aria-label={`${names.main}${names.sub ? `（${names.sub}）` : ""}，${src}${backstage ? `，${backstage.label}` : ""}${c.has_conflict ? "，有冲突" : ""}${e.custom ? `，换装：${e.custom}` : e.look ? "，可换装" : ""}，查看详情`}
      className="lift group flex size-full flex-col overflow-hidden rounded-card bg-surface text-left shadow-card"
    >
      <span className="relative block w-full shrink-0 bg-fill">
        <NpcFace image={c.avatar} name={names.main} dim={off} />
        {c.has_conflict && (
          <span className="absolute top-2 left-2 inline-flex h-[22px] items-center gap-1 rounded-full bg-danger px-2 text-caption font-medium whitespace-nowrap text-on-accent shadow-btn" title="有模组在抢这个角色的同一项内容，点开看是哪几个">
            <TriangleAlert className="size-3" />
            冲突
          </span>
        )}
        {e.look && <LookBadge look={e.look} custom={e.custom} />}
        {beautified && (
          <span className="absolute top-2 right-2 grid size-[22px] place-items-center rounded-full bg-raised/90 text-accent-ink shadow-btn" title="被美化过：有模组换了立绘或外观">
            <Sparkles className="size-3" />
          </span>
        )}
      </span>
      <span className="flex min-h-0 w-full flex-1 flex-col px-3 pt-2 pb-2.5">
        <span className={cx("block truncate text-callout leading-5 font-medium", off ? "text-ink-3" : "text-ink")} title={names.main}>
          {names.main}
        </span>
        <span className="block h-4 truncate text-caption leading-4 text-ink-3" title={names.sub ?? undefined}>
          {names.sub ?? " "}
        </span>
        <span className="mt-1.5 block truncate text-caption leading-4" title={c.source === "vanilla" ? "游戏自带的角色" : `${c.source_suite_name ?? ""}${off ? "（已停用）" : ""}`}>
          <span className={cx("font-medium", c.source === "vanilla" ? "text-ink-2" : off ? "text-ink-4" : "text-accent-ink")}>{src}</span>
          {off && <span className="text-ink-4"> · 已停用</span>}
          {backstage && (
            <span className="text-ink-3" title={backstage.hint}>
              {" "}
              · {backstage.label}
            </span>
          )}
        </span>
        <span className={cx("num mt-1 block truncate text-caption leading-4", line ? "text-ink-3" : "text-ink-4")} title={line ?? undefined}>
          {line ?? "没有模组改动它"}
        </span>
      </span>
    </button>
  );
});
