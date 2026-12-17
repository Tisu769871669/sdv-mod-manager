// V1.6 Q 节：启动加速与耗时体检。
// - 首页加载卡片：显示后端给的「正在做什么」和已用秒数；到标题画面后显示「这次用时 X 秒，比上次快/慢 Y 秒」
// - 「问题修复 → 启动体检」：最近一次启动、8 个阶段耗时条、拖慢启动的模组（只列后端给的高置信条目）、体检建议、
//   「音乐边播边读」开关、最近 50 次启动历史
// 拿不准归属的耗时一律照后端 explain_zh 说明，不在前端算到某个模组头上。
import { useMemo, useState, type ReactNode } from "react";
import { Cpu, Gauge, History as HistoryIcon, Layers, ListMusic, MonitorCog, PowerOff, RotateCcw, Timer, TriangleAlert, Undo2, Volume2, Zap } from "lucide-react";
import type { BootHealthAdvisory, BootModChangeItem, BootOptimizationItemPreview, BootRunDiff, BootRunSummary, BootStageTiming, BootTimingBreakdown } from "../lib/ipc-types";
import type { LaunchState } from "../lib/app-context";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { useAsync, useNow } from "../lib/hooks";
import { cx, formatBeijing, formatBytes } from "../lib/format";
import { Modal, ModalIcon, useConfirm, useToast } from "./overlays";
import { useModActions } from "./DisableImpactModal";
import { Badge, Button, EmptyState, ErrorState, LoadingBlock } from "./ui";

/* ══════════════════════════ 小工具 ══════════════════════════ */

/** 78800 → 「78.8 秒」；超过 100 秒不带小数 */
export function fmtSecs(ms: number | null | undefined): string {
  if (ms == null) return "—";
  const s = ms / 1000;
  return `${s >= 100 ? Math.round(s) : Math.round(s * 10) / 10} 秒`;
}

/** 和上次比：-38700 → 「比上次快 39 秒」 */
export function deltaText(ms: number | null | undefined): string | null {
  if (ms == null) return null;
  const s = Math.round(Math.abs(ms) / 1000);
  if (s < 1) return "和上次差不多";
  return ms < 0 ? `比上次快 ${s} 秒` : `比上次慢 ${s} 秒`;
}

const RUN_STATUS: Record<string, { label: string; tone: "success" | "warning" | "danger" | "neutral" }> = {
  completed: { label: "到了标题画面", tone: "success" },
  exited_before_title: { label: "没到标题画面就关了", tone: "neutral" },
  crashed: { label: "启动时闪退", tone: "danger" },
  timeout: { label: "等了 10 分钟还没到标题画面", tone: "warning" },
  aborted: { label: "中途停止", tone: "neutral" },
};
const runStatus = (s: string) => RUN_STATUS[s] ?? { label: "没记全", tone: "neutral" as const };

/* ══════════════════════════ 首页加载卡片 ══════════════════════════ */

/** 加载中：已用秒数（每秒走一次） */
export function LaunchElapsed({ launch }: { launch: LaunchState }) {
  const now = useNow(1000);
  if (!launch.startedAt) return null;
  const s = Math.max(0, Math.floor((now - launch.startedAt) / 1000));
  return (
    <span className="num shrink-0 text-caption text-ink-3" data-testid="home-launch-elapsed">
      已用 {s} 秒
    </span>
  );
}

/** 到标题画面后：这次用时 X 秒，比上次快/慢 Y 秒（读启动历史里这一次的记录） */
export function BootReadyLine({ launch }: { launch: LaunchState }) {
  const id = launch.bootRunId ?? null;
  const runs = useAsync(() => (id ? api.listBootRuns({ limit: 5 }) : Promise.resolve(null)), [id]);
  const run = runs.data?.runs.find((r) => r.run_id === id) ?? null;
  const total = run?.total_to_title_ms ?? launch.titleReadyMs ?? null;
  if (total == null) return null;
  const d = deltaText(run?.delta_vs_prev_ms);
  return (
    <p className="mt-0.5 truncate text-caption text-ink-3" data-testid="home-launch-took">
      这次用时 <span className="num">{fmtSecs(total)}</span>
      {d ? `，${d}` : ""}
    </p>
  );
}

/* ══════════════════════════ 启动体检页签 ══════════════════════════ */

export function BootPerfPanel() {
  const { version, launch } = useApp();
  // 新的一次启动记下来（到标题画面 / 退出）后重新读
  const runKey = `${launch.phase === "ready" || launch.phase === "exited" ? launch.phase : "x"}:${launch.bootRunId ?? ""}`;
  const runs = useAsync(() => api.listBootRuns({ limit: 50 }), [version, runKey]);
  const latest = runs.data?.latest_completed ?? runs.data?.runs[0] ?? null;
  const detail = useAsync(() => (latest ? api.getBootRunDetail({ run_id: latest.run_id }) : Promise.resolve(null)), [latest?.run_id, version]);
  const opt = useAsync(() => api.previewBootOptimizations(), [version, runKey]);
  const [openRun, setOpenRun] = useState<BootRunSummary | null>(null);

  // 体检建议：以「现在的模组库」算出来的为准（停用按钮要看现在开没开），再补上这次日志里才看得到的
  const advisories = useMemo(() => {
    const live = opt.data?.advisories ?? [];
    const seen = new Set(live.map((a) => a.advisory_id));
    return [...live, ...(detail.data?.breakdown.advisories ?? []).filter((a) => !seen.has(a.advisory_id))];
  }, [opt.data, detail.data]);

  if (runs.error && !runs.data) return <ErrorState error={runs.error} onRetry={runs.reload} />;
  if (!runs.data) return <LoadingBlock rows={6} />;

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pb-10" data-testid="boot-panel">
      <div className="mx-auto max-w-[1100px] space-y-6">
        <p className="text-footnote text-ink-3">每次从管家点「开始游戏」，都会记下到出现标题画面用了多久、慢在哪一步，并和上一次对比期间改了哪些模组。</p>

        {latest ? (
          <LatestRun run={latest} diff={detail.data?.diff ?? runs.data.latest_diff} />
        ) : (
          <div className="card">
            <EmptyState icon={<Timer className="size-5" />} title="还没有启动记录" description="从管家点「开始游戏」后，这里会显示每次启动用了多久。" />
          </div>
        )}

        {detail.data && detail.data.breakdown.stages.length > 0 && <StageBars breakdown={detail.data.breakdown} />}
        {detail.data && <SlowMods breakdown={detail.data.breakdown} />}

        {advisories.length > 0 && (
          <Block icon={<Gauge className="size-4" />} title="体检建议">
            <div className="space-y-3" data-testid="boot-advisories">
              {advisories.map((a) => (
                <AdvisoryCard key={a.advisory_id} a={a} onChanged={() => opt.reload()} />
              ))}
            </div>
          </Block>
        )}

        {opt.data?.items.map((it) => (it.optimization_id === "music_stream_vorbis" ? <MusicStreamCard key={it.optimization_id} item={it} onChanged={opt.reload} /> : null))}

        <History runs={runs.data.runs} fastest={runs.data.fastest_total_ms} median={runs.data.median_total_ms} limit={runs.data.retention_limit} onOpen={setOpenRun} />
      </div>
      {openRun && <RunDetailModal run={openRun} onClose={() => setOpenRun(null)} />}
    </div>
  );
}

function Block({ icon, title, extra, children, testId }: { icon: ReactNode; title: string; extra?: ReactNode; children: ReactNode; testId?: string }) {
  return (
    <section data-testid={testId}>
      <div className="mb-2.5 flex min-h-8 flex-wrap items-center gap-x-2 gap-y-1 px-1">
        <span className="text-ink-3 [&_svg]:size-4">{icon}</span>
        <h2 className="text-title3 font-semibold text-ink">{title}</h2>
        {extra && <span className="min-w-0 text-footnote text-ink-3">{extra}</span>}
      </div>
      <div className="card p-5">{children}</div>
    </section>
  );
}

/* ── 最近一次启动 ── */

function LatestRun({ run, diff }: { run: BootRunSummary; diff: BootRunDiff | null }) {
  const st = runStatus(run.status);
  const d = deltaText(diff?.delta_ms ?? run.delta_vs_prev_ms);
  return (
    <Block icon={<Timer className="size-4" />} title="最近一次启动" testId="boot-latest">
      <div className="flex flex-wrap items-end gap-x-6 gap-y-2">
        <div>
          <p className="num text-display font-semibold text-ink" data-testid="boot-latest-total">
            {fmtSecs(run.total_to_title_ms)}
          </p>
          <p className="text-footnote text-ink-3">从点开始到出现标题画面</p>
        </div>
        {d && (
          <p className={cx("text-callout font-medium", (diff?.delta_ms ?? run.delta_vs_prev_ms ?? 0) < 0 ? "text-success" : "text-warning")} data-testid="boot-latest-delta">
            {d}
          </p>
        )}
        <div className="min-w-[200px] flex-1 text-footnote text-ink-3">
          <p>
            {formatBeijing(run.launched_at)}（北京时间）{run.profile_name ? ` · 方案「${run.profile_name}」` : ""}
          </p>
          <p>
            <Badge size="xs" tone={st.tone}>
              {st.label}
            </Badge>
            <span className="ml-2">
              加载了 <span className="num">{run.loaded_mod_count}</span> 个模组、<span className="num">{run.content_pack_count}</span> 个内容包
            </span>
          </p>
        </div>
      </div>
      {diff && <DiffView diff={diff} />}
    </Block>
  );
}

const CHANGE_GROUPS: { key: "installed" | "uninstalled" | "updated" | "enabled" | "disabled"; label: string }[] = [
  { key: "installed", label: "新装" },
  { key: "uninstalled", label: "删掉" },
  { key: "updated", label: "更新" },
  { key: "enabled", label: "启用" },
  { key: "disabled", label: "停用" },
];

function DiffView({ diff }: { diff: BootRunDiff }) {
  const groups = CHANGE_GROUPS.map((g) => ({ ...g, items: diff[g.key] as BootModChangeItem[] })).filter((g) => g.items.length > 0);
  const nothing = groups.length === 0 && diff.optimization_changes.length === 0;
  return (
    <div className="mt-4 rounded-ctl bg-fill px-3.5 py-3" data-testid="boot-diff">
      <p className="text-footnote font-medium text-ink">和上一次（{formatBeijing(diff.previous_launched_at)}）比，期间改了什么</p>
      {diff.summary_zh && <p className="mt-0.5 text-footnote text-ink-2">{diff.summary_zh}</p>}
      {nothing ? (
        <p className="mt-1.5 text-footnote text-ink-3">两次之间没有装、删、更新、启用或停用模组。</p>
      ) : (
        <ul className="mt-2 space-y-1.5">
          {groups.map((g) => (
            <li key={g.key} className="flex items-start gap-2 text-footnote" data-change={g.key}>
              <span className="w-10 shrink-0 font-medium text-ink-2">{g.label}</span>
              <span className="min-w-0 flex-1 [overflow-wrap:anywhere] text-ink-2">
                {g.items.map((m, i) => (
                  <span key={`${m.suite_key}-${i}`}>
                    {i > 0 && "、"}
                    {m.display_name}
                    {g.key === "updated" && m.old_version && m.new_version ? <span className="num text-ink-3">（{m.old_version} → {m.new_version}）</span> : null}
                  </span>
                ))}
              </span>
            </li>
          ))}
          {diff.optimization_changes.map((c) => (
            <li key={c} className="flex items-start gap-2 text-footnote">
              <span className="w-10 shrink-0 font-medium text-ink-2">加速</span>
              <span className="min-w-0 flex-1 text-ink-2">{c}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/* ── 8 个阶段 ── */

function StageBars({ breakdown }: { breakdown: BootTimingBreakdown }) {
  const stages = [...breakdown.stages].sort((a, b) => a.order - b.order);
  const max = Math.max(1, ...stages.map((s) => s.duration_ms));
  return (
    <Block icon={<Layers className="size-4" />} title="慢在哪一步" extra={breakdown.precision_ms >= 1000 ? "日志里只记到整秒，每段可能差 1 秒" : undefined} testId="boot-stages">
      <ol className="space-y-3">
        {stages.map((s) => (
          <StageRow key={s.stage_key} s={s} max={max} />
        ))}
      </ol>
    </Block>
  );
}

function StageRow({ s, max }: { s: BootStageTiming; max: number }) {
  const w = Math.max(s.duration_ms > 0 ? 2 : 0, (s.duration_ms / max) * 100);
  return (
    <li data-stage={s.stage_key}>
      <div className="flex items-baseline gap-3">
        <span className="num w-4 shrink-0 text-caption text-ink-4">{s.order}</span>
        <span className="min-w-0 flex-1 text-footnote font-medium text-ink">{s.title_zh}</span>
        <span className="num shrink-0 text-footnote text-ink-2">{fmtSecs(s.duration_ms)}</span>
        <span className="num w-12 shrink-0 text-right text-caption text-ink-4">{Math.round(s.share_pct)}%</span>
      </div>
      <div className="mt-1 ml-7 h-2 overflow-hidden rounded-full bg-fill-2" role="img" aria-label={`${s.title_zh} ${fmtSecs(s.duration_ms)}`}>
        <div className="h-full rounded-full bg-accent" style={{ width: `${w}%` }} />
      </div>
      {s.explain_zh && <p className="mt-1 ml-7 text-caption leading-relaxed text-ink-3">{s.explain_zh}</p>}
    </li>
  );
}

/* ── 拖慢启动的模组（只列高置信） ── */

function SlowMods({ breakdown }: { breakdown: BootTimingBreakdown }) {
  const list = breakdown.slow_mods.filter((m) => m.confidence === "exact" || m.confidence === "high");
  return (
    <Block icon={<Zap className="size-4" />} title="拖慢启动的模组" extra="只列能确定是它的；拿不准的不算到具体模组头上" testId="boot-slow-mods">
      {list.length === 0 ? (
        <p className="text-footnote text-ink-3">这次没有能确定拖慢启动的单个模组。</p>
      ) : (
        <ul className="space-y-2">
          {list.map((m, i) => (
            <li key={`${m.mod_name}-${i}`} className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5">
              <span className="min-w-0 text-callout font-medium [overflow-wrap:anywhere] text-ink">{m.display_name ?? m.mod_name}</span>
              <span className="num shrink-0 text-footnote text-warning">约 {fmtSecs(m.duration_ms)}</span>
              <span className="w-full text-caption text-ink-3">{m.summary_zh}</span>
            </li>
          ))}
        </ul>
      )}
    </Block>
  );
}

/* ── 体检建议 ── */

function AdvisoryCard({ a, onChanged }: { a: BootHealthAdvisory; onChanged: () => void }) {
  const { navigate, gameRunning, launch } = useApp();
  const playing = gameRunning && launch.phase !== "exited";
  const confirm = useConfirm();
  const { toggle, pending } = useModActions();
  const icon =
    a.advisory_id === "integrated_gpu_detected" ? <MonitorCog className="size-4" /> : a.advisory_id === "speedy_audio_file_lock_race" ? <Volume2 className="size-4" /> : a.severity === "warning" ? <TriangleAlert className="size-4" /> : <Cpu className="size-4" />;

  let body: ReactNode = null;
  let action: ReactNode = null;

  if (a.advisory_id === "stardropium_sinz_cache_conflict") {
    const sa = a.suggested_action;
    if (sa && sa.kind === "toggle_mods" && !sa.enable) {
      const stop = async () => {
        const ok = await confirm({
          title: `停用「${sa.display_name}」？`,
          confirmText: "停用 SinZ",
          message: (
            <div className="space-y-2.5" data-testid="sinz-confirm">
              <p className="whitespace-pre-line text-ink">{sa.consequence_zh}</p>
              <ul className="space-y-1 text-footnote">
                {a.estimated_saving_zh && <li>能省：{a.estimated_saving_zh}</li>}
                <li>会修好：偶尔丢音效的问题</li>
                <li>注意：它的切地图加速那部分没测过</li>
                <li>后悔了可以在「后悔药」里一键撤销</li>
              </ul>
            </div>
          ),
        });
        if (!ok) return;
        const done = await toggle({ target_type: "suite", targets: [sa.suite_key], enable: false, label: sa.display_name, doneMessage: "后悔了可以点撤销，也可以在「后悔药」里撤销。" });
        if (done) onChanged();
      };
      action = (
        <div className="flex flex-col items-end gap-1">
          <Button size="sm" variant="secondary" icon={<PowerOff className="size-3.5" />} disabled={playing} loading={pending.has(sa.suite_key)} onClick={stop} data-testid="sinz-disable">
            停用 SinZ
          </Button>
          {playing && <span className="text-caption text-warning">游戏开着时不能改模组</span>}
        </div>
      );
    }
  } else if (a.advisory_id === "duplicate_ui_themes") {
    action = (
      <Button size="sm" variant="secondary" icon={<Layers className="size-3.5" />} onClick={() => navigate("profiles", { tab: "exclusive", search: a.action_target ?? undefined })} data-testid="ui-themes-open">
        去「界面美化」单选组
      </Button>
    );
  } else if (a.advisory_id === "integrated_gpu_detected") {
    body = (
      <div className="mt-2 rounded-ctl bg-fill px-3 py-2.5 text-footnote leading-relaxed text-ink-2" data-testid="gpu-guide">
        <p className="font-medium text-ink">怎么让游戏用独立显卡（需要你自己在 Windows 里设置）：</p>
        <ol className="mt-1 list-decimal space-y-0.5 pl-5">
          <li>打开 Windows「设置 → 系统 → 屏幕 → 显示卡」（Windows 10 叫「图形设置」）。</li>
          <li>点「浏览」，找到游戏文件夹里的 StardewModdingAPI.exe，添加进来。</li>
          <li>点它的「选项」，选「高性能」，保存。下次开始游戏生效。</li>
        </ol>
        <p className="mt-1 text-ink-3">提速幅度没实测；电脑只有核显的话这一步没有用。</p>
      </div>
    );
  } else if (a.advisory_id === "speedy_audio_file_lock_race") {
    body = <p className="mt-1.5 text-footnote font-medium text-ink-2">影响：会偶尔丢音效，不影响存档。</p>;
  }

  return (
    <div className="flex flex-wrap items-start gap-x-4 gap-y-2 rounded-ctl bg-fill px-4 py-3" data-advisory={a.advisory_id}>
      <span className={cx("mt-0.5 shrink-0", a.severity === "warning" ? "text-warning" : "text-ink-3")}>{icon}</span>
      <div className="min-w-[240px] flex-1">
        <p className="text-callout font-medium text-ink">{a.title_zh}</p>
        <p className="mt-0.5 text-footnote leading-relaxed text-ink-2">{a.detail_zh}</p>
        {a.estimated_saving_zh && <p className="mt-0.5 text-footnote text-success">{a.estimated_saving_zh}</p>}
        {body}
      </div>
      {action && <div className="shrink-0">{action}</div>}
    </div>
  );
}

/* ── 音乐边播边读 ── */

const MUSIC_STATUS: Record<string, { label: string; tone: "success" | "warning" | "neutral" }> = {
  not_applied: { label: "没开", tone: "neutral" },
  applied: { label: "已开启", tone: "success" },
  outdated: { label: "模组库变了，需要刷新", tone: "warning" },
  disabled: { label: "已停用", tone: "neutral" },
  not_needed: { label: "用不上", tone: "neutral" },
};

function MusicStreamCard({ item, onChanged }: { item: BootOptimizationItemPreview; onChanged: () => void }) {
  const { gameRunning, launch, bump } = useApp();
  const playing = gameRunning && launch.phase !== "exited";
  const toast = useToast();
  const confirm = useConfirm();
  const [busy, setBusy] = useState<"apply" | "revert" | null>(null);
  const st = MUSIC_STATUS[item.status] ?? { label: "状态未知", tone: "neutral" as const };
  const on = item.status === "applied" || item.status === "outdated";

  const undoToast = (title: string, message: string, jobId: string | null) =>
    toast.push({
      tone: "success",
      title,
      message,
      duration: 8000,
      action: jobId
        ? {
            label: "撤销",
            onClick: () =>
              void api
                .rollbackJob({ job_id: jobId })
                .then(() => {
                  toast.success("已撤销");
                  bump();
                  onChanged();
                })
                .catch((e) => toast.error("没能撤销", e)),
          }
        : undefined,
    });

  const apply = async (refresh: boolean) => {
    setBusy("apply");
    try {
      const pre = await api.applyBootOptimization({ optimization_id: item.optimization_id, dry_run: true });
      const ok = await confirm({
        title: refresh ? "按现在的模组库刷新「音乐边播边读」？" : "开启「音乐边播边读」？",
        confirmText: refresh ? "刷新" : "开启",
        message: (
          <div className="space-y-2" data-testid="music-confirm">
            <p>
              会处理 <b className="num">{pre.patched_mod_count}</b> 个音乐包里的 <b className="num">{pre.patched_track_count}</b> 首背景音乐（共 <span className="num">{formatBytes(pre.patched_ogg_bytes)}</span>），改成边播边读。
            </p>
            <p>不会动音效和环境音，不改音量、循环。会生成一个管家自己的小模组，随时可以撤销。</p>
          </div>
        ),
      });
      if (!ok) return;
      const r = await api.applyBootOptimization({ optimization_id: item.optimization_id, dry_run: false });
      undoToast(refresh ? "已按现在的模组库刷新" : "已开启音乐边播边读", "下次开始游戏生效。后悔了可以点撤销，也可以在「后悔药」里撤销。", r.job_id);
      bump();
      onChanged();
    } catch (e) {
      toast.error(refresh ? "没能刷新" : "没能开启", e);
    } finally {
      setBusy(null);
    }
  };

  const revert = async () => {
    const ok = await confirm({
      title: "撤销「音乐边播边读」？",
      confirmText: "撤销",
      message: <p>管家生成的这个小模组会移进回收站，背景音乐恢复成原来的读法。之前手动装的同类模组不会自动重新打开。</p>,
    });
    if (!ok) return;
    setBusy("revert");
    try {
      const r = await api.revertBootOptimization({ optimization_id: item.optimization_id, mode: "trash" });
      undoToast("已撤销音乐边播边读", "移进了回收站，可以在回收站还原，也可以在「后悔药」里撤销。", r.job_id);
      bump();
      onChanged();
    } catch (e) {
      toast.error("没能撤销", e);
    } finally {
      setBusy(null);
    }
  };

  return (
    <Block icon={<ListMusic className="size-4" />} title="音乐边播边读" testId="boot-music">
      <div className="flex flex-wrap items-start gap-x-6 gap-y-3">
        <div className="min-w-[260px] flex-1 space-y-1.5">
          <p className="flex flex-wrap items-center gap-2 text-callout text-ink">
            把大音乐包里的长背景音乐改成边播边读，启动时不用先把整首歌解压进内存。
            <span data-testid="music-status">
              <Badge size="xs" tone={st.tone}>
                {st.label}
              </Badge>
            </span>
          </p>
          <p className="text-footnote text-ink-2" data-testid="music-counts">
            命中 <span className="num">{item.eligible_mod_count}</span> 个音乐包、<span className="num">{item.eligible_track_count}</span> 首背景音乐，共 <span className="num">{formatBytes(item.eligible_ogg_bytes)}</span>。
          </p>
          <p className="text-footnote text-ink-3">
            不会动音效和环境音（<span className="num">{item.untouched_sound_or_wav_count}</span> 个保持原样），不改音量和循环，不影响玩法。
          </p>
          {item.expected_benefit_zh && <p className="text-footnote text-success">{item.expected_benefit_zh}</p>}
          {item.external_accelerator_detected && <p className="text-footnote text-ink-3">检测到「{item.external_accelerator_detected}」也在加速音频，开启后主要是省内存。</p>}
          {item.notes_zh.map((n) => (
            <p key={n} className="flex items-start gap-1.5 rounded-ctl bg-warning-soft px-2.5 py-1.5 text-footnote text-ink-2" data-testid="music-note">
              <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-warning" />
              <span className="min-w-0">{n}</span>
            </p>
          ))}
          {item.affected_mods.length > 0 && (
            <details className="text-caption text-ink-3">
              <summary className="cursor-pointer select-none">看看是哪些音乐包</summary>
              <ul className="mt-1 space-y-0.5">
                {item.affected_mods.map((m) => (
                  <li key={m.unique_id} className="flex gap-2">
                    <span className="min-w-0 flex-1 truncate" title={m.display_name}>
                      {m.display_name}
                    </span>
                    <span className="num shrink-0">
                      {m.eligible_music_track_count} 首 · {formatBytes(m.eligible_ogg_bytes)}
                    </span>
                  </li>
                ))}
              </ul>
            </details>
          )}
        </div>
        <div className="flex shrink-0 flex-col items-end gap-1.5">
          <div className="flex flex-wrap justify-end gap-2">
            {item.status === "outdated" && (
              <Button size="sm" variant="primary" icon={<RotateCcw className="size-3.5" />} disabled={playing || !!busy} loading={busy === "apply"} onClick={() => apply(true)} data-testid="music-refresh">
                按现在的模组库刷新
              </Button>
            )}
            {on ? (
              <Button size="sm" variant="secondary" icon={<Undo2 className="size-3.5" />} disabled={playing || !!busy} loading={busy === "revert"} onClick={revert} data-testid="music-revert">
                撤销
              </Button>
            ) : item.status !== "not_needed" ? (
              <Button size="sm" variant="primary" icon={<Zap className="size-3.5" />} disabled={playing || !!busy || item.eligible_track_count === 0} loading={busy === "apply"} onClick={() => apply(false)} data-testid="music-apply">
                一键开启
              </Button>
            ) : null}
          </div>
          {playing && (
            <span className="text-caption text-warning" data-testid="music-game-running">
              游戏开着时不能改，先退出游戏
            </span>
          )}
        </div>
      </div>
    </Block>
  );
}

/* ── 历史 ── */

function History({ runs, fastest, median, limit, onOpen }: { runs: BootRunSummary[]; fastest: number | null; median: number | null; limit: number; onOpen: (r: BootRunSummary) => void }) {
  return (
    <Block
      icon={<HistoryIcon className="size-4" />}
      title="启动历史"
      extra={
        <>
          最近 <span className="num">{runs.length}</span> 次（最多记 <span className="num">{limit}</span> 次）
          {fastest != null && <> · 最快 <span className="num">{fmtSecs(fastest)}</span></>}
          {median != null && <> · 一般 <span className="num">{fmtSecs(median)}</span></>}
        </>
      }
      testId="boot-history"
    >
      {runs.length === 0 ? (
        <p className="text-footnote text-ink-3">还没有记录。</p>
      ) : (
        <ul className="-my-1">
          {runs.map((r) => {
            const st = runStatus(r.status);
            const d = deltaText(r.delta_vs_prev_ms);
            return (
              <li key={r.run_id}>
                <button type="button" className="flex w-full flex-wrap items-center gap-x-4 gap-y-0.5 rounded-ctl px-2 py-2 text-left hover:bg-fill" onClick={() => onOpen(r)} data-run={r.run_id}>
                  <span className="num shrink-0 text-footnote text-ink-2">{formatBeijing(r.launched_at)}</span>
                  <span className="min-w-0 flex-1 truncate text-footnote text-ink-3" title={r.profile_name ?? undefined}>
                    {r.profile_name ? `方案「${r.profile_name}」` : "—"}
                  </span>
                  <Badge size="xs" tone={st.tone}>
                    {st.label}
                  </Badge>
                  <span className="num w-20 shrink-0 text-right text-callout font-medium text-ink">{fmtSecs(r.total_to_title_ms)}</span>
                  <span className={cx("w-28 shrink-0 text-right text-caption", (r.delta_vs_prev_ms ?? 0) < 0 ? "text-success" : "text-ink-3")}>{d ?? ""}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Block>
  );
}

function RunDetailModal({ run, onClose }: { run: BootRunSummary; onClose: () => void }) {
  const d = useAsync(() => api.getBootRunDetail({ run_id: run.run_id }), [run.run_id]);
  const st = runStatus(run.status);
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-2xl"
      icon={
        <ModalIcon>
          <Timer className="size-4" />
        </ModalIcon>
      }
      title={`${formatBeijing(run.launched_at)} 这次启动`}
      subtitle={`${st.label} · ${fmtSecs(run.total_to_title_ms)}${deltaText(run.delta_vs_prev_ms) ? ` · ${deltaText(run.delta_vs_prev_ms)}` : ""}`}
      footer={
        <Button variant="primary" onClick={onClose}>
          知道了
        </Button>
      }
    >
      <div className="space-y-4" data-testid="boot-run-detail">
        {d.error && !d.data ? (
          <ErrorState compact error={d.error} onRetry={d.reload} />
        ) : !d.data ? (
          <LoadingBlock rows={4} />
        ) : (
          <>
            {d.data.diff && <DiffView diff={d.data.diff} />}
            {d.data.breakdown.stages.length > 0 && (
              <ol className="space-y-3">
                {[...d.data.breakdown.stages]
                  .sort((a, b) => a.order - b.order)
                  .map((s) => (
                    <StageRow key={s.stage_key} s={s} max={Math.max(1, ...d.data!.breakdown.stages.map((x) => x.duration_ms))} />
                  ))}
              </ol>
            )}
            {!run.has_log_snapshot && <p className="text-caption text-ink-3">这次的原始日志已经清掉了（只留最近 20 次），上面的耗时拆分还在。</p>}
          </>
        )}
      </div>
    </Modal>
  );
}

