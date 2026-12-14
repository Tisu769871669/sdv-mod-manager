import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Bell,
  CircleAlert,
  Copy,
  ExternalLink,
  FileText,
  GitBranch,
  Locate,
  Network,
  RefreshCw,
  Stethoscope,
  TriangleAlert,
} from "lucide-react";
import type { DependencyGraphResponse, DependencyIssue, DepGraphEdge, DepGraphNode, SmapiLogEntry, SmapiLogReport } from "../lib/ipc-types";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBeijing, formatBytes, formatMs, formatNumber } from "../lib/format";
import { ISSUE_TYPE } from "../lib/labels";
import { useToast } from "../components/overlays";
import { useModActions } from "../components/DisableImpactModal";
import {
  Badge,
  Button,
  EmptyState,
  ErrorState,
  LoadingBlock,
  SearchBox,
  Segmented,
  SubTabs,
  ViewHeader,
} from "../components/ui";

type Tab = "deps" | "log";

export default function DiagnosticsPage() {
  const { overview, version } = useApp();
  const [tab, setTab] = useState<Tab>("deps");
  const [focus, setFocus] = useState<string | null>(null);
  const graph = useAsync(() => api.getDependencyGraph(), [version]);

  useIntent("diagnostics", (i) => {
    if (i.tab === "log" || i.tab === "deps") setTab(i.tab);
    if (i.suiteKey) {
      setTab("deps");
      setFocus(`suite:${i.suiteKey}`);
    }
  });

  const errCount = graph.data?.issues.filter((i) => i.severity === "error").length ?? 0;
  return (
    <>
      <ViewHeader
        title="问题修复"
        description="缺前置、装重复、上次游戏的报错，都在这里用大白话说明，并给出修复办法"
        actions={
          <Button size="sm" variant="secondary" icon={<RefreshCw className={cx("size-3.5", graph.loading && "animate-spin")} />} onClick={graph.reload}>
            重新检查
          </Button>
        }
      >
        <SubTabs
          value={tab}
          onChange={setTab}
          items={[
            { value: "deps", label: "模组体检", icon: <Network className="size-3.5" />, count: graph.data?.issues.length, alert: errCount > 0 },
            { value: "log", label: "上次游戏的报错", icon: <FileText className="size-3.5" />, count: overview?.counts.smapi_error_count, alert: (overview?.counts.smapi_error_count ?? 0) > 0 },
          ]}
        />
      </ViewHeader>
      {tab === "deps" ? (
        graph.error && !graph.data ? (
          <ErrorState error={graph.error} onRetry={graph.reload} />
        ) : !graph.data ? (
          <LoadingBlock rows={8} />
        ) : (
          <DepsTab graph={graph.data} focus={focus} setFocus={setFocus} />
        )
      ) : (
        <LogTab />
      )}
    </>
  );
}

// ─────────────────────────── 依赖体检 ───────────────────────────

const ISSUE_ORDER: DependencyIssue["issue_type"][] = [
  "missing_required",
  "disabled_required",
  "outdated_dep",
  "duplicate_unique_id",
  "broken_manifest",
  "unmet_minimum_api",
  "orphan_translation",
];

function DepsTab({ graph, focus, setFocus }: { graph: DependencyGraphResponse; focus: string | null; setFocus: (id: string | null) => void }) {
  const { openSuite } = useApp();
  const [type, setType] = useState<DependencyIssue["issue_type"] | "all">("all");
  const [nodeSearch, setNodeSearch] = useState("");
  const [showGraph, setShowGraph] = useState(false);

  const counts = useMemo(() => {
    const m = new Map<string, number>();
    for (const i of graph.issues) m.set(i.issue_type, (m.get(i.issue_type) ?? 0) + 1);
    return m;
  }, [graph.issues]);
  const issues = type === "all" ? graph.issues : graph.issues.filter((i) => i.issue_type === type);
  const nodeById = useMemo(() => new Map(graph.nodes.map((n) => [n.id, n])), [graph.nodes]);

  // focus 可以是组件 ID 或 suite:<key>
  const focusId = useMemo(() => {
    if (!focus) return null;
    if (focus.startsWith("suite:")) {
      const key = focus.slice(6);
      const cands = graph.nodes.filter((n) => n.suite_key === key);
      cands.sort((a, b) => b.in_degree + b.out_degree - (a.in_degree + a.out_degree));
      return cands[0]?.id ?? null;
    }
    return nodeById.has(focus) ? focus : null;
  }, [focus, graph.nodes, nodeById]);

  useEffect(() => {
    if (!focus && graph.nodes.length) {
      const top = [...graph.nodes].sort((a, b) => b.in_degree - a.in_degree)[0];
      if (top) setFocus(top.id);
    }
  }, [focus, graph.nodes, setFocus]);

  const searchHits = useMemo(() => {
    const q = nodeSearch.trim().toLowerCase();
    if (!q) return [];
    return graph.nodes.filter((n) => n.id.toLowerCase().includes(q) || n.display_name.toLowerCase().includes(q)).slice(0, 8);
  }, [nodeSearch, graph.nodes]);

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-6 pb-8">
      <div className="flex flex-wrap items-center gap-2">
        <Segmented
          value={type}
          onChange={setType}
          items={[
            { value: "all" as const, label: "全部", count: graph.issues.length },
            ...ISSUE_ORDER.filter((t) => counts.get(t)).map((t) => ({ value: t, label: ISSUE_TYPE[t].label, count: counts.get(t) })),
          ]}
        />
        <span className="text-[12.5px] text-n-text-3">红色的会让模组失效，建议先处理</span>
      </div>
      {issues.length === 0 ? (
        <div className="mt-4 flex items-center gap-4 rounded-[var(--n-radius-lg)] border border-dashed border-n-accent-line bg-n-accent-soft px-6 py-8">
          <Stethoscope className="size-8 text-n-accent" />
          <div>
            <p className="text-[16px] font-semibold">没有发现问题</p>
            <p className="text-[13px] text-n-text-2">所有模组的前置都齐了，安心开玩吧。</p>
          </div>
        </div>
      ) : (
        <ul className="mt-4 grid gap-3 xl:grid-cols-2" data-testid="issue-list">
          {issues.map((i, idx) => (
            <IssueCard key={`${i.unique_id}-${idx}`} issue={i} graph={graph} nodeById={nodeById} onGraph={() => (nodeById.has(i.unique_id) ? setFocus(i.unique_id) : i.suite_key && setFocus(`suite:${i.suite_key}`), setShowGraph(true))} />
          ))}
        </ul>
      )}

      <details className="group mt-6" open={showGraph} onToggle={(e) => setShowGraph((e.target as HTMLDetailsElement).open)}>
        <summary className="flex cursor-pointer list-none items-center gap-2 text-[14px] font-semibold text-n-text-2 select-none hover:text-n-text">
          <GitBranch className="size-4" />
          高级：查看模组之间的依赖关系图
          <span className="text-[12.5px] font-normal text-n-text-3">（谁需要谁，一目了然）</span>
        </summary>
      <div className="mt-3">
        {/* 关系图 */}
        <section className="card flex min-h-[420px] flex-col">
          <div className="flex items-center gap-2 border-b border-line px-4 py-2.5">
            <GitBranch className="size-4 text-pine" />
            <h3 className="shrink-0 text-[13px] font-semibold text-ink">依赖关系图</h3>
            <span className="hidden truncate text-[12px] text-ink-mute 2xl:inline">只显示选中模组需要谁、谁需要它</span>
            <div className="relative ml-auto w-[200px]">
              <SearchBox value={nodeSearch} onChange={setNodeSearch} placeholder="找一个模组" />
              {searchHits.length > 0 && (
                <ul className="absolute top-full right-0 z-20 mt-1 w-[280px] overflow-hidden rounded-xl border border-line bg-surface shadow-raised">
                  {searchHits.map((n) => (
                    <li key={n.id}>
                      <button
                        type="button"
                        className="flex w-full flex-col px-3 py-1.5 text-left hover:bg-linen"
                        onClick={() => {
                          setFocus(n.id);
                          setNodeSearch("");
                        }}
                      >
                        <span className="truncate text-[12.5px] font-medium text-ink">{n.display_name}</span>
                        <span className="num truncate text-[10.5px] text-ink-mute">{n.id}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
          {focusId ? (
            <NeighborhoodGraph graph={graph} centerId={focusId} nodeById={nodeById} onFocus={setFocus} onOpen={openSuite} />
          ) : (
            <EmptyState title="点上面任意问题的「看关系」，或搜一个模组" />
          )}
        </section>
      </div>
      </details>
    </div>
  );
}

const EDGE_STYLE: Record<DepGraphEdge["status"], { stroke: string; dash?: string; label: string }> = {
  ok: { stroke: "var(--n-accent-line)", label: "正常" },
  missing: { stroke: "var(--n-danger)", dash: "5 4", label: "缺失" },
  disabled: { stroke: "var(--n-danger)", dash: "2 4", label: "已停用" },
  outdated: { stroke: "var(--n-warn)", label: "版本过低" },
};

function NeighborhoodGraph({
  graph,
  centerId,
  nodeById,
  onFocus,
  onOpen,
}: {
  graph: DependencyGraphResponse;
  centerId: string;
  nodeById: Map<string, DepGraphNode>;
  onFocus: (id: string) => void;
  onOpen: (suiteKey: string) => void;
}) {
  const [hover, setHover] = useState<string | null>(null);
  const center = nodeById.get(centerId)!;
  const up = dedupeEdges(graph.edges.filter((e) => e.from_id === centerId), (e) => e.to_id);
  const down = dedupeEdges(graph.edges.filter((e) => e.to_id === centerId), (e) => e.from_id);
  const MAX = 12;
  const upShown = up.slice(0, MAX);
  const downShown = down.slice(0, MAX);
  const rows = Math.max(upShown.length, downShown.length, 1);
  const W = 760;
  const rowH = 40;
  const H = Math.max(260, rows * rowH + 60);
  const nodeW = 210;
  const colX = { up: 16, center: W / 2 - nodeW / 2, down: W - nodeW - 16 };
  const yFor = (i: number, n: number) => H / 2 - ((n - 1) * rowH) / 2 + i * rowH;
  const cy = H / 2;

  const NodeBox = ({ node, x, y, emphasis, edge }: { node: DepGraphNode; x: number; y: number; emphasis?: boolean; edge?: DepGraphEdge }) => {
    const missing = !node.installed;
    const fill = emphasis ? "var(--n-accent)" : missing ? "var(--n-danger-soft)" : node.enabled ? "var(--n-surface)" : "var(--n-sunk)";
    const stroke = emphasis ? "var(--n-accent-hover)" : missing ? "var(--n-danger-line)" : hover === node.id ? "var(--n-accent)" : "var(--n-line-strong)";
    const text = emphasis ? "var(--n-on-accent)" : missing ? "var(--n-danger-ink)" : node.enabled ? "var(--n-text)" : "var(--n-text-3)";
    const h = emphasis ? 52 : 30;
    return (
      <g
        transform={`translate(${x}, ${y - h / 2})`}
        className="cursor-pointer"
        onMouseEnter={() => setHover(node.id)}
        onMouseLeave={() => setHover(null)}
        onClick={() => (emphasis ? node.suite_key && onOpen(node.suite_key) : onFocus(node.id))}
      >
        <title>
          {`${node.display_name}\n${node.id}${node.version ? ` v${node.version}` : ""}\n${missing ? "未安装" : node.enabled ? "已启用" : "已停用"}${edge ? `\n依赖状态：${EDGE_STYLE[edge.status].label}${edge.minimum_version ? `（≥ ${edge.minimum_version}）` : ""}` : ""}\n${emphasis ? "点击打开详情" : "点击以此为中心"}`}
        </title>
        <rect width={nodeW} height={h} rx={emphasis ? 12 : 8} fill={fill} stroke={stroke} strokeWidth={emphasis ? 0 : 1.2} />
        {!emphasis && <circle cx={12} cy={h / 2} r={3.5} fill={missing ? "var(--n-danger)" : node.enabled ? "var(--n-accent)" : "var(--n-text-4)"} />}
        <text x={emphasis ? 14 : 22} y={emphasis ? 22 : h / 2 + 4} fontSize={emphasis ? 13.5 : 11.5} fontWeight={600} fill={text}>
          {truncate(node.display_name, emphasis ? 26 : 26)}
        </text>
        {emphasis && (
          <text x={14} y={39} fontSize={10.5} fill="var(--n-on-accent)" opacity={0.75} fontFamily="var(--font-mono)">
            {truncate(node.id, 32)} {node.version ? `v${node.version}` : ""}
          </text>
        )}
      </g>
    );
  };

  return (
    <div className="flex flex-1 flex-col">
      <div className="flex items-center gap-3 border-b border-line bg-canvas px-4 py-1.5 text-[11px] text-ink-mute">
        <span>
          ← 上游前置 <b className="num text-ink">{up.length}</b>
        </span>
        <span>
          下游依赖 → <b className="num text-ink">{down.length}</b>
        </span>
        <span className="flex-1" />
        {(Object.keys(EDGE_STYLE) as DepGraphEdge["status"][]).map((k) => (
          <span key={k} className="flex items-center gap-1">
            <svg width="18" height="6">
              <line x1="0" y1="3" x2="18" y2="3" stroke={EDGE_STYLE[k].stroke === "var(--n-accent-line)" ? "var(--n-accent)" : EDGE_STYLE[k].stroke} strokeWidth="2" strokeDasharray={EDGE_STYLE[k].dash} />
            </svg>
            {EDGE_STYLE[k].label}
          </span>
        ))}
      </div>
      <div className="scroll-thin flex-1 overflow-auto p-2">
        <svg viewBox={`0 0 ${W} ${H}`} className="h-auto w-full min-w-[620px]" role="img" aria-label={`${center.display_name} 的依赖邻域图`}>
          {upShown.map((e, i) => {
            const y = yFor(i, upShown.length);
            const st = EDGE_STYLE[e.status];
            const x1 = colX.center;
            const x2 = colX.up + nodeW;
            return (
              <path
                key={`u${e.to_id}`}
                d={`M${x1},${cy} C${x1 - 70},${cy} ${x2 + 70},${y} ${x2},${y}`}
                fill="none"
                stroke={hover === e.to_id ? "var(--n-accent)" : st.stroke === "var(--n-accent-line)" ? "var(--n-accent-line)" : st.stroke}
                strokeWidth={e.is_required ? 2 : 1.2}
                strokeDasharray={st.dash ?? (e.is_required ? undefined : "3 3")}
              />
            );
          })}
          {downShown.map((e, i) => {
            const y = yFor(i, downShown.length);
            const st = EDGE_STYLE[e.status];
            const x1 = colX.center + nodeW;
            const x2 = colX.down;
            return (
              <path
                key={`d${e.from_id}`}
                d={`M${x1},${cy} C${x1 + 70},${cy} ${x2 - 70},${y} ${x2},${y}`}
                fill="none"
                stroke={hover === e.from_id ? "var(--n-accent)" : st.stroke === "var(--n-accent-line)" ? "var(--n-accent-line)" : st.stroke}
                strokeWidth={e.is_required ? 2 : 1.2}
                strokeDasharray={st.dash ?? (e.is_required ? undefined : "3 3")}
              />
            );
          })}
          {upShown.map((e, i) => {
            const n = nodeById.get(e.to_id);
            return n ? <NodeBox key={`un${n.id}`} node={n} x={colX.up} y={yFor(i, upShown.length)} edge={e} /> : null;
          })}
          {downShown.map((e, i) => {
            const n = nodeById.get(e.from_id);
            return n ? <NodeBox key={`dn${n.id}`} node={n} x={colX.down} y={yFor(i, downShown.length)} edge={e} /> : null;
          })}
          <NodeBox node={center} x={colX.center} y={cy} emphasis />
          {up.length === 0 && (
            <text x={colX.up + 8} y={cy + 4} fontSize={11.5} fill="var(--n-text-4)">
              无前置依赖
            </text>
          )}
          {down.length === 0 && (
            <text x={colX.down + 8} y={cy + 4} fontSize={11.5} fill="var(--n-text-4)">
              没有模组依赖它
            </text>
          )}
          {up.length > MAX && (
            <text x={colX.up + 8} y={H - 8} fontSize={11} fill="var(--n-text-3)">
              … 另有 {up.length - MAX} 个前置
            </text>
          )}
          {down.length > MAX && (
            <text x={colX.down + 8} y={H - 8} fontSize={11} fill="var(--n-text-3)">
              … 另有 {down.length - MAX} 个下游
            </text>
          )}
        </svg>
      </div>
      <div className="flex items-center gap-2 border-t border-line px-4 py-2 text-[11.5px] text-ink-mute">
        <span className="truncate">
          中心：<b className="text-ink">{center.display_name}</b> · {center.category ?? "未安装"} · 入度 {center.in_degree} / 出度 {center.out_degree}
        </span>
        <span className="flex-1" />
        {center.suite_key && (
          <Button size="xs" variant="secondary" onClick={() => onOpen(center.suite_key!)}>
            打开详情
          </Button>
        )}
        {center.nexus_url && (
          <Button size="xs" variant="ghost" icon={<ExternalLink className="size-3" />} onClick={() => openExternalUrl(center.nexus_url!)}>
            Nexus
          </Button>
        )}
      </div>
    </div>
  );
}

/** 同一对节点可能同时声明 ContentPackFor 与 Dependencies：合并为一条，保留更严重的状态 */
function dedupeEdges(edges: DepGraphEdge[], keyOf: (e: DepGraphEdge) => string): DepGraphEdge[] {
  const rank: Record<DepGraphEdge["status"], number> = { ok: 0, outdated: 1, disabled: 2, missing: 3 };
  const m = new Map<string, DepGraphEdge>();
  for (const e of edges) {
    const k = keyOf(e);
    const prev = m.get(k);
    if (!prev) m.set(k, e);
    else
      m.set(k, {
        ...prev,
        status: rank[e.status] > rank[prev.status] ? e.status : prev.status,
        is_required: prev.is_required || e.is_required,
        minimum_version: prev.minimum_version ?? e.minimum_version,
      });
  }
  return [...m.values()];
}

function truncate(s: string, n: number) {
  return s.length > n ? s.slice(0, n - 1) + "…" : s;
}

// ─────────────────────────── SMAPI 日志医生 ───────────────────────────

function LogTab() {
  const { version, openSuite, refreshLogStats } = useApp();
  const toast = useToast();
  const files = useAsync(() => api.listSmapiLogs(), [version]);
  const [path, setPath] = useState<string | null>(null);
  const report = useAsync(async () => {
    const parsed = await api.parseSmapiLog({ log_path: path });
    if (path === null) await refreshLogStats();
    return parsed;
  }, [path, version, refreshLogStats]);
  const [kind, setKind] = useState<"errors" | "warnings" | "alerts" | "skipped">("errors");
  const r = report.data;

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-6 pb-8">
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <span className="text-[13px] text-n-text-3">看哪一次的游戏记录：</span>
        <select className="field h-9 w-[360px]" value={path ?? ""} onChange={(e) => setPath(e.target.value || null)}>
          <option value="">最近一次游戏</option>
          {(files.data ?? [])
            .filter((f) => !f.is_latest)
            .map((f) => (
              <option key={f.path} value={f.path}>
                {f.filename} · {formatBeijing(f.modified_at)} · {formatBytes(f.size_bytes)}
              </option>
            ))}
        </select>
        {r && <span className="truncate text-[12px] text-ink-mute" title={r.log_path}>记录于 {formatBeijing(r.modified_at)}</span>}
        <span className="flex-1" />
        <Button size="sm" variant="secondary" icon={<RefreshCw className={cx("size-3.5", report.loading && "animate-spin")} />} onClick={report.reload}>
          重新读取
        </Button>
      </div>

      {report.error ? (
        <ErrorState error={report.error} onRetry={report.reload} title="没能读懂游戏日志" />
      ) : !r ? (
        <LoadingBlock rows={6} />
      ) : (
        <>
          <div className="grid grid-cols-2 gap-2.5 md:grid-cols-3 xl:grid-cols-6">
            <MiniStat label="游戏版本" value={r.game_version ?? "—"} />
            <MiniStat label="SMAPI 版本" value={r.smapi_version ?? "—"} />
            <MiniStat label="成功加载的模组" value={formatNumber(r.loaded_mod_count)} />
            <MiniStat label="内容包" value={formatNumber(r.content_pack_count)} />
            <MiniStat label="进游戏总耗时" value={formatMs(r.total_load_ms)} tone="amber" />
            <MiniStat label="报错 / 警告 / 没加载" value={`${r.error_count} / ${r.warn_count} / ${r.skipped_count}`} tone={r.error_count ? "clay" : undefined} />
          </div>

          <div className="mt-4 grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
            <LoadTimeChart report={r} onOpen={openSuite} />
            <section className="card flex min-h-[420px] flex-col">
              <div className="flex items-center gap-2 border-b border-line px-4 py-2.5">
                <Segmented
                  size="sm"
                  className="flex-wrap"
                  value={kind}
                  onChange={setKind}
                  items={[
                    { value: "errors", label: "报错", count: r.error_count },
                    { value: "warnings", label: "警告", count: r.warn_count },
                    { value: "alerts", label: <span className="text-mist">提醒 / 更新</span>, count: r.alert_count },
                    { value: "skipped", label: "没加载的模组", count: r.skipped_count },
                  ]}
                />
              </div>
              <div className="scroll-thin max-h-[560px] flex-1 space-y-2 overflow-y-auto p-3">
                {kind === "skipped" ? (
                  r.skipped_mods.length === 0 ? (
                    <EmptyState title="所有模组都加载成功了" />
                  ) : (
                    r.skipped_mods.map((m) => (
                      <LogCard
                        key={m.name}
                        tone="clay"
                        title={m.name}
                        hint={m.zh_hint}
                        raw={m.reason}
                        action={m.matched_suite_key ? () => openSuite(m.matched_suite_key!) : undefined}
                      />
                    ))
                  )
                ) : r[kind].length === 0 ? (
                  <EmptyState title={{ errors: "上次游戏没有报错", warnings: "没有警告", alerts: "没有提醒" }[kind]} />
                ) : (
                  r[kind].map((e) => (
                    <EntryCard
                      key={e.line_number}
                      e={e}
                      onOpen={openSuite}
                      onCopy={() => {
                        void navigator.clipboard?.writeText(e.message).then(
                          () => toast.success("已复制原始日志"),
                          () => toast.warning("复制失败"),
                        );
                      }}
                    />
                  ))
                )}
              </div>
            </section>
          </div>
        </>
      )}
    </div>
  );
}

function MiniStat({ label, value, tone }: { label: string; value: ReactNode; tone?: "amber" | "clay" }) {
  return (
    <div className="card px-3.5 py-2.5">
      <p className="text-[11px] font-medium text-ink-mute">{label}</p>
      <p className={cx("num mt-0.5 truncate text-[18px] font-semibold", tone === "amber" ? "text-amber-ink" : tone === "clay" ? "text-clay" : "text-ink")}>{value}</p>
    </div>
  );
}

/** 加载耗时 Top 20：单系列、单色相水平条形图，直接数值标签 + 悬停提示 */
function LoadTimeChart({ report, onOpen }: { report: SmapiLogReport; onOpen: (k: string) => void }) {
  const data = report.load_times_top;
  const max = Math.max(1, ...data.map((d) => d.load_ms));
  const total = report.total_load_ms ?? data.reduce((n, d) => n + d.load_ms, 0);
  const [hover, setHover] = useState<number | null>(null);
  return (
    <section className="card flex flex-col">
      <div className="flex items-center justify-between border-b border-line px-4 py-2.5">
        <h3 className="text-[13px] font-semibold text-ink">最拖慢进游戏的 20 个模组</h3>
        <span className="text-[11px] text-ink-mute">点击条目打开模组详情</span>
      </div>
      <ol className="space-y-[2px] px-4 py-3" role="list" aria-label="加载耗时排行">
        {data.map((d, i) => {
          const pct = (d.load_ms / max) * 100;
          const share = total ? (d.load_ms / total) * 100 : 0;
          return (
            <li key={d.mod_name + i}>
              <button
                type="button"
                disabled={!d.matched_suite_key}
                onClick={() => d.matched_suite_key && onOpen(d.matched_suite_key)}
                onMouseEnter={() => setHover(i)}
                onMouseLeave={() => setHover(null)}
                className={cx("grid w-full grid-cols-[18px_minmax(0,170px)_minmax(0,1fr)_56px] items-center gap-2 rounded-md px-1 py-[3px] text-left", hover === i && "bg-linen")}
                title={`${d.mod_name}\n${d.category ?? "未知分类"}\n加载耗时 ${formatMs(d.load_ms)}（占总耗时 ${share.toFixed(1)}%）`}
              >
                <span className="num text-right text-[10.5px] text-ink-faint">{i + 1}</span>
                <span className="truncate text-[12px] text-ink">{d.mod_name}</span>
                <span className="relative h-3.5">
                  <span
                    className={cx("absolute inset-y-0 left-0 rounded-r-[4px] transition-colors", hover === i ? "bg-pine-hover" : "bg-pine")}
                    style={{ width: `max(${pct}%, 3px)` }}
                  />
                </span>
                <span className="num text-right text-[11.5px] text-ink-soft">{formatMs(d.load_ms)}</span>
              </button>
            </li>
          );
        })}
      </ol>
      <p className="mt-auto border-t border-line px-4 py-2 text-[11px] text-ink-mute">
        Top 20 合计 <span className="num">{formatMs(data.reduce((n, d) => n + d.load_ms, 0))}</span> · 全部模组合计 <span className="num">{formatMs(total)}</span>
      </p>
    </section>
  );
}

function EntryCard({ e, onOpen, onCopy }: { e: SmapiLogEntry; onOpen: (k: string) => void; onCopy: () => void }) {
  return (
    <LogCard
      tone={e.level === "error" ? "clay" : e.level === "alert" ? "mist" : "amber"}
      title={e.matched_suite_name ?? e.source}
      meta={`[${e.source}] 第 ${e.line_number} 行 · ${formatBeijing(e.timestamp)}`}
      hint={e.zh_hint}
      raw={e.message}
      action={e.matched_suite_key ? () => onOpen(e.matched_suite_key!) : undefined}
      onCopy={onCopy}
    />
  );
}

function LogCard({
  tone,
  title,
  meta,
  hint,
  raw,
  action,
  onCopy,
}: {
  tone: "clay" | "amber" | "mist";
  title: string;
  meta?: string;
  hint: string | null;
  raw: string;
  action?: () => void;
  onCopy?: () => void;
}) {
  return (
    <div className={cx("rounded-xl border px-3.5 py-2.5", tone === "clay" ? "border-clay-line bg-clay-soft/40" : tone === "mist" ? "border-mist-line bg-mist-soft/40" : "border-amber-line bg-amber-soft/40")}>
      <div className="flex items-center gap-2">
        {tone === "clay" ? <CircleAlert className="size-4 shrink-0 text-clay" /> : tone === "mist" ? <Bell className="size-4 shrink-0 text-mist" /> : <TriangleAlert className="size-4 shrink-0 text-amber" />}
        <span className="min-w-0 truncate text-[13px] font-semibold text-ink">{title}</span>
      </div>
      <p className="mt-1.5 text-[13px] font-medium text-ink">{hint ?? "这条信息还没有中文解释，可以把原文复制给模组作者或群友看看。"}</p>
      <details className="mt-1">
        <summary className="cursor-pointer text-[12px] text-ink-mute select-none">查看日志原文{meta ? `（${meta}）` : ""}</summary>
        <p className="num mt-1 text-[11.5px] leading-relaxed break-words text-ink-mute select-text">{raw}</p>
      </details>
      <div className="mt-2 flex items-center gap-1.5">
        {action && (
          <Button size="xs" variant="secondary" icon={<Locate className="size-3" />} onClick={action}>
            打开这个模组
          </Button>
        )}
        {onCopy && (
          <Button size="xs" variant="ghost" icon={<Copy className="size-3" />} onClick={onCopy}>
            复制原文（发给别人求助）
          </Button>
        )}
      </div>
    </div>
  );
}

// ─────────────────────────── 问题卡片：人话说明 + 一键修复 ───────────────────────────

function IssueCard({
  issue: i,
  graph,
  nodeById,
  onGraph,
}: {
  issue: DependencyIssue;
  graph: DependencyGraphResponse;
  nodeById: Map<string, DepGraphNode>;
  onGraph: () => void;
}) {
  const { openSuite, navigate, overview, gameRunning } = useApp();
  const { toggle, uninstall } = useModActions();
  const [busy, setBusy] = useState(false);
  const meta = ISSUE_TYPE[i.issue_type];
  const target = i.target_id ? nodeById.get(i.target_id) : undefined;
  const idTail = i.target_id ? (i.target_id.split(".").pop() ?? i.target_id).replace(/([a-z])([A-Z])/g, "$1 $2") : "";
  const targetName = target?.installed && target.display_name !== i.target_id ? target.display_name : idTail;
  const err = i.severity === "error";

  let explain = meta.hint;
  let fix: { label: string; run: () => void | Promise<unknown> } | null = null;
  switch (i.issue_type) {
    case "missing_required":
      explain = `「${i.mod_name}」需要先装「${targetName}」才能用。`;
      fix = { label: `去找「${targetName}」`, run: () => navigate("search", { tab: "online", search: targetName }) };
      break;
    case "disabled_required":
      explain = `「${i.mod_name}」需要的「${targetName}」被停用了。`;
      if (target?.suite_key) fix = { label: `启用「${targetName}」`, run: () => toggle({ target_type: "suite", targets: [target.suite_key!], enable: true, label: targetName }) };
      break;
    case "outdated_dep":
      explain = `「${i.mod_name}」需要更新版本的「${targetName}」。`;
      fix = { label: `更新「${targetName}」`, run: () => navigate("updates", { tab: "queue", suiteKey: target?.suite_key ?? undefined }) };
      break;
    case "duplicate_unique_id":
      explain = `「${i.mod_name}」装了两份，游戏只认一份。打开看看，把旧的那份卸载掉。`;
      if (i.suite_key) fix = { label: "看看是哪两份", run: () => openSuite(i.suite_key!, "components") };
      break;
    case "broken_manifest":
      explain = `「${i.mod_name}」的说明文件坏了，通常重新下载安装一次就好。`;
      fix = { label: "去 N 网重新下载", run: () => navigate("search", { tab: "online", search: i.mod_name }) };
      break;
    case "unmet_minimum_api":
      explain = `「${i.mod_name}」需要更新的 SMAPI，当前 ${overview?.smapi_installed_version ?? "版本"} 太旧。`;
      if (overview?.smapi_update_url) fix = { label: "下载新版 SMAPI", run: () => openExternalUrl(overview.smapi_update_url!) };
      break;
    case "orphan_translation":
      explain = `「${i.mod_name}」翻译的模组已经不在了，留着没用。`;
      if (i.suite_key) fix = { label: "卸载这个汉化包", run: () => uninstall([{ suite_key: i.suite_key!, display_name: i.mod_name }]) };
      break;
  }
  const blockedByGame = gameRunning && (i.issue_type === "disabled_required" || i.issue_type === "orphan_translation");

  return (
    <li className="flex gap-4 rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface p-4 shadow-[var(--n-shadow-1)]">
      <span className={cx("mt-0.5 grid size-9 shrink-0 place-items-center rounded-full", err ? "bg-n-danger-soft text-n-danger" : "bg-n-warn-soft text-n-warn-ink")}>
        {err ? <CircleAlert className="size-[18px]" /> : <TriangleAlert className="size-[18px]" />}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <Badge size="xs" tone={meta.tone}>
            {meta.label}
          </Badge>
          <button type="button" className="min-w-0 truncate text-[14.5px] font-semibold hover:underline" onClick={() => i.suite_key && openSuite(i.suite_key)}>
            {i.mod_name}
          </button>
        </div>
        <p className="mt-1 text-[13.5px] text-n-text-2">{explain}</p>
        <div className="mt-3 flex flex-wrap items-center gap-2">
          {fix && (
            <Button
              size="sm"
              variant={err ? "primary" : "secondary"}
              loading={busy}
              disabled={blockedByGame}
              title={blockedByGame ? "游戏还开着，先退出游戏" : undefined}
              onClick={async () => {
                setBusy(true);
                try {
                  await fix!.run();
                } finally {
                  setBusy(false);
                }
              }}
            >
              {fix.label}
            </Button>
          )}
          {i.suggested_url && (
            <Button size="sm" variant="ghost" icon={<ExternalLink className="size-3.5" />} onClick={() => openExternalUrl(i.suggested_url!)}>
              在 N 网打开
            </Button>
          )}
          {graph.nodes.length > 0 && (
            <Button size="sm" variant="ghost" icon={<GitBranch className="size-3.5" />} onClick={onGraph}>
              看关系
            </Button>
          )}
        </div>
        <details className="mt-2 text-[12px] text-n-text-3">
          <summary className="cursor-pointer select-none">查看详情</summary>
          <p className="mt-1">{i.message}</p>
          <p className="num mt-0.5 break-all">
            {i.unique_id}
            {i.target_id ? ` → ${i.target_id}` : ""}
          </p>
        </details>
      </div>
    </li>
  );
}
