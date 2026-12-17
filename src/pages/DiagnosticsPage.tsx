import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Bell,
  CircleAlert,
  CloudDownload,
  Copy,
  ExternalLink,
  PackagePlus,
  Search,
  ShieldAlert,
  Split,
  FileText,
  GitBranch,
  Locate,
  Network,
  RefreshCw,
  Stethoscope,
  TriangleAlert,
  Timer,
} from "lucide-react";
import type { DependencyGraphResponse, DependencyIssue, DepGraphEdge, DepGraphNode, MissingDepItem, MissingDepsResponse, SmapiLogEntry, SmapiLogReport } from "../lib/ipc-types";
import { requiredByText, sourceLabel, usePrereqInstaller } from "../components/PrereqInstaller";
import { LogIssueList, ShareLogButton } from "../components/LogDoctor";
import { BisectPanel } from "../components/BisectWizard";
import { BootPerfPanel } from "../components/BootPerf";
import { api, openExternalUrl } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatBeijing, formatBytes, formatMs, formatNumber, textTitle } from "../lib/format";
import { ISSUE_TYPE } from "../lib/labels";
import { useToast } from "../components/overlays";
import { useModActions } from "../components/DisableImpactModal";
import { Badge, Button, EmptyState, ErrorState, LoadingBlock, SearchBox, Segmented, Select, ViewHeader } from "../components/ui";

type Tab = "deps" | "log" | "crash" | "boot";

export default function DiagnosticsPage() {
  const { overview, version } = useApp();
  const [tab, setTab] = useState<Tab>("deps");
  const [focus, setFocus] = useState<string | null>(null);
  const graph = useAsync(() => api.getDependencyGraph(), [version]);

  useIntent("diagnostics", (i) => {
    if (i.tab === "log" || i.tab === "deps" || i.tab === "crash" || i.tab === "boot") setTab(i.tab);
    if (i.suiteKey) {
      setTab("deps");
      setFocus(`suite:${i.suiteKey}`);
    }
  });

  const errCount = graph.data?.issues.filter((i) => i.severity === "error").length ?? 0;
  const bisect = useAsync(() => api.bisectStatus(), [version]);
  return (
    <>
      <ViewHeader
        title="问题修复"
        description="缺前置、装重复、上次游戏的报错，都在这里用大白话说明并给出修法；闪退找不到原因时，用二分排查一步步找出是哪个模组"
        actions={
          <Button size="sm" variant="secondary" icon={<RefreshCw className={cx("size-3.5", graph.loading && "animate-spin")} />} onClick={graph.reload}>
            重新检查
          </Button>
        }
      >
        <Segmented
          value={tab}
          onChange={setTab}
          items={[
            { value: "deps", label: "模组体检", icon: <Network className="size-3.5" />, count: graph.data?.issues.length, alert: errCount > 0 },
            { value: "log", label: "上次游戏的报错", icon: <FileText className="size-3.5" />, count: overview?.counts.smapi_error_count, alert: (overview?.counts.smapi_error_count ?? 0) > 0 },
            { value: "boot", label: "启动体检", icon: <Timer className="size-3.5" /> },
            { value: "crash", label: !bisect.data ? "闪退排查" : bisect.data.status === "testing" ? `闪退排查 · 第 ${bisect.data.round_number} 轮` : "闪退排查 · 有结果了", icon: <Split className="size-3.5" />, alert: !!bisect.data },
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
      ) : tab === "log" ? (
        <LogTab />
      ) : tab === "boot" ? (
        <BootPerfPanel />
      ) : (
        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pb-8">
          <BisectPanel />
        </div>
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
  const { openSuite, version, overview } = useApp();
  const hasMissing = graph.issues.some((i) => i.issue_type === "missing_required" || i.issue_type === "outdated_dep");
  const res = useAsync(() => (hasMissing ? api.resolveMissingDeps() : Promise.resolve(null)), [version, hasMissing]);
  const premium = (res.data?.nexus_account_mode ?? overview?.nexus_account_mode) === "premium";
  const installer = usePrereqInstaller(res.data?.nxm_registered ?? overview?.nxm_registered ?? false, premium);
  const byKey = useMemo(() => new Map((res.data?.items ?? []).map((i) => [i.key, i])), [res.data]);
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
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pb-8">
      <CompatSummary />
      {hasMissing && <MissingDepsPanel res={res.data ?? null} loading={res.loading} error={res.error} onRetry={res.reload} onInstall={installer.start} />}
      {installer.modal}
      <div className="flex flex-wrap items-center gap-2">
        <Segmented
          value={type}
          onChange={setType}
          items={[
            { value: "all" as const, label: "全部", count: graph.issues.length },
            ...ISSUE_ORDER.filter((t) => counts.get(t)).map((t) => ({ value: t, label: ISSUE_TYPE[t].label, count: counts.get(t) })),
          ]}
        />
        <span className="text-footnote text-ink-3">红色的会让模组失效，建议先处理</span>
      </div>
      {issues.length === 0 ? (
        <div className="card mt-4 flex items-center gap-4 px-6 py-8">
          <Stethoscope className="size-8 text-ink-3" />
          <div>
            <p className="text-title3 font-semibold">没有发现问题</p>
            <p className="text-footnote text-ink-2">所有模组的前置都齐了，安心开玩吧。</p>
          </div>
        </div>
      ) : (
        <ul className="mt-4 grid grid-cols-1 gap-4 xl:grid-cols-2" data-testid="issue-list">
          {issues.map((i, idx) => (
            <IssueCard
              key={`${i.unique_id}-${idx}`}
              issue={i}
              graph={graph}
              nodeById={nodeById}
              prereq={i.target_id ? byKey.get(i.target_id.toLowerCase()) : undefined}
              prereqLoading={res.loading && !res.data}
              onInstall={(item) => installer.start([item])}
              onGraph={() => (nodeById.has(i.unique_id) ? setFocus(i.unique_id) : i.suite_key && setFocus(`suite:${i.suite_key}`), setShowGraph(true))} />
          ))}
        </ul>
      )}

      <details className="group mt-6" open={showGraph} onToggle={(e) => setShowGraph((e.target as HTMLDetailsElement).open)}>
        <summary className="flex cursor-pointer list-none items-center gap-2 text-callout font-semibold text-ink-2 select-none hover:text-ink">
          <GitBranch className="size-4" />
          高级：查看模组之间的依赖关系图
          <span className="text-footnote font-normal text-ink-3">（谁需要谁，一目了然）</span>
        </summary>
      <div className="mt-3">
        {/* 关系图 */}
        <section className="card flex min-h-[420px] flex-col">
          <div className="flex items-center gap-2 border-b border-sep px-4 py-2.5">
            <GitBranch className="size-4 text-ink-3" />
            <h3 className="shrink-0 text-footnote font-semibold text-ink">依赖关系图</h3>
            <span className="hidden truncate text-caption text-ink-3 2xl:inline">只显示选中模组需要谁、谁需要它</span>
            <div className="relative ml-auto w-[200px]">
              <SearchBox value={nodeSearch} onChange={setNodeSearch} placeholder="找一个模组" />
              {searchHits.length > 0 && (
                <ul className="absolute top-full right-0 z-20 mt-1 w-[280px] overflow-hidden rounded-card bg-surface shadow-float">
                  {searchHits.map((n) => (
                    <li key={n.id}>
                      <button
                        type="button"
                        className="flex w-full flex-col px-3 py-1.5 text-left hover:bg-fill"
                        onClick={() => {
                          setFocus(n.id);
                          setNodeSearch("");
                        }}
                      >
                        <span className="truncate text-footnote font-medium text-ink" title={n.display_name}>{n.display_name}</span>
                        <span className="num truncate text-caption text-ink-3" title={n.id}>{n.id}</span>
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

/** 官方兼容列表的两个关键数：已损坏、有非官方修复，点了直接去资产库筛出来 */
function CompatSummary() {
  const { overview, navigate } = useApp();
  const c = overview?.counts;
  if (!c || (c.compat_broken_count === 0 && c.compat_unofficial_count === 0)) return null;
  return (
    <div className="card mb-4 flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3" data-testid="compat-summary">
      <ShieldAlert className="size-5 shrink-0 text-danger" />
      <div className="min-w-[200px] flex-1">
        <p className="text-callout font-semibold text-ink">SMAPI 官方兼容列表</p>
        <p className="text-footnote text-ink-3">按官方记录，有些模组在当前游戏里已经不能用，或者有网友做的修复版</p>
      </div>
      {c.compat_broken_count > 0 && (
        <Button size="sm" variant="tinted" className="max-w-full" onClick={() => navigate("library", { bucket: "compat_problem" })} data-testid="compat-broken-link">
          已损坏 <span className="num">{formatNumber(c.compat_broken_count)}</span> 个
        </Button>
      )}
      {c.compat_unofficial_count > 0 && (
        <Button size="sm" variant="secondary" className="max-w-full" onClick={() => navigate("library", { bucket: "compat_unofficial" })} data-testid="compat-unofficial-link">
          有非官方修复 <span className="num">{formatNumber(c.compat_unofficial_count)}</span> 个
        </Button>
      )}
    </div>
  );
}

function MissingDepsPanel({
  res,
  loading,
  error,
  onRetry,
  onInstall,
}: {
  res: MissingDepsResponse | null;
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  onInstall: (items: MissingDepItem[]) => void;
}) {
  const { navigate } = useApp();
  const found = (res?.items ?? []).filter((i) => i.found);
  const premium = res?.nexus_account_mode === "premium";
  return (
    <section className="card mb-4" data-testid="prereq-panel" aria-label="缺的前置">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-sep px-5 py-3">
        <PackagePlus className="size-5 shrink-0 text-ink-3" />
        <div className="min-w-[180px] flex-1">
          <p className="text-callout font-semibold text-ink">缺的前置</p>
          <p className="text-footnote text-ink-3">已按模组 ID 在 smapi.io 查到准确的名字和下载地址{premium ? "，会员可以直接装好" : "，免费账号会引导你在 N 网点下载"}</p>
        </div>
        {found.length > 0 && (
          <Button variant="primary" size="sm" icon={<CloudDownload className="size-4" />} onClick={() => onInstall(found)} data-testid="prereq-install-all" className="max-w-full">
            <span className="min-w-0 truncate">把缺的前置全部装上（{found.length} 个）</span>
          </Button>
        )}
      </div>
      {loading && !res ? (
        <p className="flex items-center gap-2 px-5 py-4 text-footnote text-ink-3">
          <RefreshCw className="size-3.5 animate-spin" />
          正在向 smapi.io 查询准确的模组名…
        </p>
      ) : error && !res ? (
        <div className="flex flex-wrap items-center gap-2 px-5 py-4 text-footnote text-ink-2">
          <span className="min-w-0 flex-1">查不到前置信息（可能是网络问题）。可以稍后重试，或者点下面问题卡片里的「手动搜索」。</span>
          <Button size="xs" variant="secondary" onClick={onRetry}>
            重试
          </Button>
        </div>
      ) : (
        <ul className="divide-y divide-sep" data-testid="prereq-list">
          {(res?.items ?? []).map((i) => (
            <li key={i.key} className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1.5 px-5 py-2.5">
              <div className="min-w-[200px] flex-1">
                <div className="flex min-w-0 items-center gap-2">
                  <span className="min-w-0 truncate text-footnote font-semibold text-ink" title={i.unique_id ? `${i.name}（${i.unique_id}）` : i.name}>
                    {i.name}
                  </span>
                  {i.reason === "transitive" && <Badge size="xs" plain>前置的前置</Badge>}
                  {i.reason === "outdated" && <Badge size="xs" tone="warning">版本太旧</Badge>}
                  {i.compat_status === "broken" || i.compat_status === "abandoned" || i.compat_status === "obsolete" ? (
                    <Badge size="xs" tone="danger" title="SMAPI 官方兼容列表说它在当前游戏里可能不能用">官方标记不能用</Badge>
                  ) : null}
                </div>
                <p className={cx("text-caption break-words", i.found ? "text-ink-3" : "text-danger")}>{i.found ? requiredByText(i) : i.not_found_reason ?? "查不到这个模组"}</p>
              </div>
              {i.found ? (
                <span className="flex shrink-0 items-center gap-2 text-caption text-ink-3">
                  <span>{sourceLabel(i)}</span>
                  {i.latest_version && <span className="num">v{i.latest_version}</span>}
                  <Button size="xs" variant="secondary" onClick={() => onInstall([i])}>
                    {i.reason === "outdated" ? "更新" : "装上"}
                  </Button>
                </span>
              ) : (
                <span className="flex shrink-0 items-center gap-1.5">
                  <Button size="xs" variant="secondary" icon={<Search className="size-3" />} onClick={() => navigate("search", { tab: "online", search: (i.unique_id ?? i.name).split(".").pop() ?? i.name })}>
                    手动搜索
                  </Button>
                  <Button size="xs" variant="ghost" icon={<ExternalLink className="size-3" />} onClick={() => openExternalUrl("https://smapi.io/mods")}>
                    smapi.io
                  </Button>
                </span>
              )}
            </li>
          ))}
        </ul>
      )}
      {res && res.errors.length > 0 && <p className="border-t border-sep px-5 py-2 text-caption text-warning">部分信息没查到：{res.errors.join("；")}</p>}
    </section>
  );
}

const EDGE_STYLE: Record<DepGraphEdge["status"], { stroke: string; dash?: string; label: string }> = {
  ok: { stroke: "var(--c-sep)", label: "正常" },
  missing: { stroke: "var(--c-danger)", dash: "5 4", label: "缺失" },
  disabled: { stroke: "var(--c-danger)", dash: "2 4", label: "已停用" },
  outdated: { stroke: "var(--c-warning)", label: "版本过低" },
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
    const fill = emphasis ? "var(--c-accent)" : missing ? "var(--c-danger-soft)" : node.enabled ? "var(--c-surface)" : "var(--c-fill)";
    const stroke = emphasis ? "var(--c-accent-hover)" : missing ? "var(--c-sep)" : hover === node.id ? "var(--c-accent)" : "var(--c-sep-strong)";
    const text = emphasis ? "var(--c-on-accent)" : missing ? "var(--c-danger)" : node.enabled ? "var(--c-ink)" : "var(--c-ink-3)";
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
        {!emphasis && <circle cx={12} cy={h / 2} r={3.5} fill={missing ? "var(--c-danger)" : node.enabled ? "var(--c-accent)" : "var(--c-ink-4)"} />}
        <text x={emphasis ? 14 : 22} y={emphasis ? 22 : h / 2 + 4} fontSize={emphasis ? 13.5 : 11.5} fontWeight={600} fill={text}>
          {truncate(node.display_name, emphasis ? 26 : 26)}
        </text>
        {emphasis && (
          <text x={14} y={39} fontSize={10.5} fill="var(--c-on-accent)" opacity={0.75} fontFamily="var(--font-mono)">
            {truncate(node.id, 32)} {node.version ? `v${node.version}` : ""}
          </text>
        )}
      </g>
    );
  };

  return (
    <div className="flex flex-1 flex-col">
      <div className="flex items-center gap-3 border-b border-sep bg-canvas px-4 py-1.5 text-caption text-ink-3">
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
              <line x1="0" y1="3" x2="18" y2="3" stroke={EDGE_STYLE[k].stroke === "var(--c-sep)" ? "var(--c-accent)" : EDGE_STYLE[k].stroke} strokeWidth="2" strokeDasharray={EDGE_STYLE[k].dash} />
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
                stroke={hover === e.to_id ? "var(--c-accent)" : st.stroke === "var(--c-sep)" ? "var(--c-sep)" : st.stroke}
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
                stroke={hover === e.from_id ? "var(--c-accent)" : st.stroke === "var(--c-sep)" ? "var(--c-sep)" : st.stroke}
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
            <text x={colX.up + 8} y={cy + 4} fontSize={11.5} fill="var(--c-ink-4)">
              无前置依赖
            </text>
          )}
          {down.length === 0 && (
            <text x={colX.down + 8} y={cy + 4} fontSize={11.5} fill="var(--c-ink-4)">
              没有模组依赖它
            </text>
          )}
          {up.length > MAX && (
            <text x={colX.up + 8} y={H - 8} fontSize={11} fill="var(--c-ink-3)">
              … 另有 {up.length - MAX} 个前置
            </text>
          )}
          {down.length > MAX && (
            <text x={colX.down + 8} y={H - 8} fontSize={11} fill="var(--c-ink-3)">
              … 另有 {down.length - MAX} 个下游
            </text>
          )}
        </svg>
      </div>
      <div className="flex items-center gap-2 border-t border-sep px-4 py-2 text-caption text-ink-3">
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
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pb-8">
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <span className="text-footnote text-ink-3">看哪一次的游戏记录：</span>
        <Select className="h-9 w-auto min-w-[360px] max-w-full" value={path ?? ""} onChange={(e) => setPath(e.target.value || null)}>
          <option value="">最近一次游戏</option>
          {(files.data ?? [])
            .filter((f) => !f.is_latest)
            .map((f) => (
              <option key={f.path} value={f.path}>
                {f.filename} · {formatBeijing(f.modified_at)} · {formatBytes(f.size_bytes)}
              </option>
            ))}
        </Select>
        {r && <span className="truncate text-caption text-ink-3" title={r.log_path}>记录于 {formatBeijing(r.modified_at)}</span>}
        <span className="flex-1" />
        <Button size="sm" variant="secondary" icon={<RefreshCw className={cx("size-3.5", report.loading && "animate-spin")} />} onClick={report.reload}>
          重新读取
        </Button>
        {r && <ShareLogButton logPath={path} />}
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
            <MiniStat label="进游戏总耗时" value={formatMs(r.total_load_ms)} tone="warning" />
            <MiniStat label="报错 / 警告 / 没加载" value={`${r.error_count} / ${r.warn_count} / ${r.skipped_count}`} tone={r.error_count ? "danger" : undefined} />
          </div>

          <div className="mt-4">
            <LogIssueList issues={r.issues ?? []} />
          </div>

          <div className="mt-4 grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
            <LoadTimeChart report={r} onOpen={openSuite} />
            <section className="card flex min-h-[420px] flex-col">
              <div className="flex items-center gap-2 border-b border-sep px-4 py-2.5">
                <Segmented
                  size="sm"
                  className="flex-wrap"
                  value={kind}
                  onChange={setKind}
                  items={[
                    { value: "errors", label: "报错", count: r.error_count },
                    { value: "warnings", label: "警告", count: r.warn_count },
                    { value: "alerts", label: "提醒 / 更新", count: r.alert_count },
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
                        tone="danger"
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

function MiniStat({ label, value, tone }: { label: string; value: ReactNode; tone?: "warning" | "danger" }) {
  return (
    <div className="card px-3.5 py-2.5">
      <p className="text-caption font-medium text-ink-3">{label}</p>
      <p className={cx("num mt-0.5 truncate text-title3 font-semibold", tone === "danger" ? "text-danger" : "text-ink")} title={textTitle(value)}>{value}</p>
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
      <div className="flex items-center justify-between border-b border-sep px-4 py-2.5">
        <h3 className="text-footnote font-semibold text-ink">最拖慢进游戏的 20 个模组</h3>
        <span className="text-caption text-ink-3">点击条目打开模组详情</span>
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
                className={cx("grid w-full grid-cols-[18px_minmax(0,170px)_minmax(0,1fr)_56px] items-center gap-2 rounded-xs px-1 py-[3px] text-left", hover === i && "bg-fill")}
                title={`${d.mod_name}\n${d.category ?? "未知分类"}\n加载耗时 ${formatMs(d.load_ms)}（占总耗时 ${share.toFixed(1)}%）`}
              >
                <span className="num text-right text-caption text-ink-4">{i + 1}</span>
                <span className="truncate text-caption text-ink" title={d.mod_name}>{d.mod_name}</span>
                <span className="relative h-3.5">
                  <span
                    className={cx("absolute inset-y-0 left-0 rounded-r-xs transition-colors", hover === i ? "bg-accent-hover" : "bg-accent")}
                    style={{ width: `max(${pct}%, 3px)` }}
                  />
                </span>
                <span className="num text-right text-caption text-ink-2">{formatMs(d.load_ms)}</span>
              </button>
            </li>
          );
        })}
      </ol>
      <p className="mt-auto border-t border-sep px-4 py-2 text-caption text-ink-3">
        Top 20 合计 <span className="num">{formatMs(data.reduce((n, d) => n + d.load_ms, 0))}</span> · 全部模组合计 <span className="num">{formatMs(total)}</span>
      </p>
    </section>
  );
}

function EntryCard({ e, onOpen, onCopy }: { e: SmapiLogEntry; onOpen: (k: string) => void; onCopy: () => void }) {
  return (
    <LogCard
      tone={e.level === "error" ? "danger" : e.level === "alert" ? "accent" : "warning"}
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
  tone: "danger" | "warning" | "accent";
  title: string;
  meta?: string;
  hint: string | null;
  raw: string;
  action?: () => void;
  onCopy?: () => void;
}) {
  return (
    <div className={cx("rounded-card px-4 py-3", tone === "danger" ? "bg-danger-soft" : tone === "accent" ? "bg-fill" : "bg-warning-soft")}>
      <div className="flex items-center gap-2">
        {tone === "danger" ? <CircleAlert className="size-4 shrink-0 text-danger" /> : tone === "accent" ? <Bell className="size-4 shrink-0 text-ink-3" /> : <TriangleAlert className="size-4 shrink-0 text-warning" />}
        <span className="min-w-0 truncate text-footnote font-semibold text-ink" title={title}>{title}</span>
      </div>
      <p className="mt-1.5 text-footnote font-medium text-ink">{hint ?? "这条信息还没有中文解释，可以把原文复制给模组作者或群友看看。"}</p>
      <details className="mt-1">
        <summary className="cursor-pointer text-caption text-ink-3 select-none">查看日志原文{meta ? `（${meta}）` : ""}</summary>
        <p className="num mt-1 text-caption leading-relaxed break-words text-ink-3 select-text">{raw}</p>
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
  prereq,
  prereqLoading,
  onInstall,
  onGraph,
}: {
  issue: DependencyIssue;
  graph: DependencyGraphResponse;
  nodeById: Map<string, DepGraphNode>;
  prereq?: MissingDepItem;
  prereqLoading?: boolean;
  onInstall: (item: MissingDepItem) => void;
  onGraph: () => void;
}) {
  const { openSuite, navigate, overview, gameRunning } = useApp();
  const { toggle, uninstall } = useModActions();
  const [busy, setBusy] = useState(false);
  const meta = ISSUE_TYPE[i.issue_type];
  const target = i.target_id ? nodeById.get(i.target_id) : undefined;
  const idTail = i.target_id ? (i.target_id.split(".").pop() ?? i.target_id).replace(/([a-z])([A-Z])/g, "$1 $2") : "";
  const targetName = prereq?.found ? prereq.name : target?.installed && target.display_name !== i.target_id ? target.display_name : idTail;
  const err = i.severity === "error";

  let explain = meta.hint;
  let fix: { label: string; run: () => void | Promise<unknown> } | null = null;
  switch (i.issue_type) {
    case "missing_required":
      explain = `「${i.mod_name}」需要先装「${targetName}」才能用。`;
      if (prereq?.found) fix = { label: `一键装上「${prereq.name}」`, run: () => onInstall(prereq) };
      else if (prereqLoading) fix = { label: "正在查准确的模组名…", run: () => undefined };
      else {
        if (prereq?.not_found_reason) explain += ` ${prereq.not_found_reason}`;
        fix = { label: `手动搜索「${targetName}」`, run: () => navigate("search", { tab: "online", search: targetName }) };
      }
      break;
    case "disabled_required":
      explain = `「${i.mod_name}」需要的「${targetName}」被停用了。`;
      if (target?.suite_key) fix = { label: `启用「${targetName}」`, run: () => toggle({ target_type: "suite", targets: [target.suite_key!], enable: true, label: targetName }) };
      break;
    case "outdated_dep":
      explain = `「${i.mod_name}」需要更新版本的「${targetName}」${prereq?.minimum_version ? `（至少 ${prereq.minimum_version}）` : ""}。`;
      fix =
        prereq?.found && prereq.latest_version
          ? { label: `一键更新「${prereq.name}」到 ${prereq.latest_version}`, run: () => onInstall(prereq) }
          : { label: `更新「${targetName}」`, run: () => navigate("updates", { tab: "queue", suiteKey: target?.suite_key ?? undefined }) };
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
  const waiting = i.issue_type === "missing_required" && !prereq && prereqLoading;

  return (
    <li className="card flex gap-3.5 p-5">
      <span className={cx("mt-0.5 shrink-0", err ? "text-danger" : "text-warning")}>
        {err ? <CircleAlert className="size-5" /> : <TriangleAlert className="size-5" />}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <Badge size="xs" tone={meta.tone}>
            {meta.label}
          </Badge>
          <button type="button" className="max-w-full min-w-0 truncate text-body font-semibold text-ink hover:underline" title={i.mod_name} onClick={() => i.suite_key && openSuite(i.suite_key)}>
            {i.mod_name}
          </button>
        </div>
        <p className="mt-1 text-callout break-words text-ink-2">{explain}</p>
        <div className="mt-3 flex flex-wrap items-center gap-2">
          {fix && (
            <Button
              size="sm"
              variant={err ? "tinted" : "secondary"}
              loading={busy || waiting}
              disabled={blockedByGame || waiting}
              data-testid={i.issue_type === "missing_required" ? "prereq-fix" : undefined}
              title={blockedByGame ? "游戏还开着，先退出游戏" : fix.label}
              className="max-w-full"
              onClick={async () => {
                setBusy(true);
                try {
                  await fix!.run();
                } finally {
                  setBusy(false);
                }
              }}
            >
              <span className="min-w-0 truncate">{fix.label}</span>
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
        <details className="mt-2 text-caption text-ink-3">
          <summary className="cursor-pointer select-none">查看详情</summary>
          <p className="mt-1 break-words">{i.message}</p>
          <p className="num mt-0.5 break-all">
            {i.unique_id}
            {i.target_id ? ` → ${i.target_id}` : ""}
          </p>
        </details>
      </div>
    </li>
  );
}
