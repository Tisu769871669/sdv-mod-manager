import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowDownToLine,
  ChevronDown,
  CircleCheck,
  ExternalLink,
  FileArchive,
  FlaskConical,
  FolderSearch,
  GitFork as Github,
  Link2,
  MessageSquareText,
  PackageCheck,
  PauseCircle,
  ShieldAlert,
  SlidersHorizontal,
  Wrench,
} from "lucide-react";
import type { ApplyUpdatesBatchResponse, I18nStrategy, InstallJobReport, ModSuite, QueueDownloadStatus, QueueItem, StagingItem } from "../lib/ipc-types";
import { api, isTauriRuntime, openExternalUrl, pickArchiveFiles } from "../lib/tauri-bridge";
import { useApp, useIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { cx, formatNumber } from "../lib/format";
import { DUAL_TRACK, I18N_STRATEGY, PRIORITY, TIER_ORDER } from "../lib/labels";
import { Popover, useToast } from "../components/overlays";
import { ModAvatar } from "../components/ModAvatar";
import { QueueChangelogPanel } from "../components/ChangelogPanel";
import { Badge, Button, EmptyState, ErrorState, Input, LoadingBlock, Menu, MenuItem, Select, SourcePill, Switch, VersionJump, ViewHeader } from "../components/ui";
import { ResultBar, setFlowResult, useFlowResult, withFilesTab, type FlowResult } from "../components/update-flow/ResultBar";
import { CollectionCard, PortraiturePackCard, ReadyRow, ReviewCard } from "../components/update-flow/StagingCards";

const DL_STATUS: Record<QueueDownloadStatus, { label: string; tone: "neutral" | "accent" | "warning" } | null> = {
  idle: null,
  waiting_browser: { label: "等浏览器下载", tone: "warning" },
  downloading: { label: "下载中", tone: "accent" },
  ready: { label: "已就绪", tone: "accent" },
  installed: { label: "已安装", tone: "neutral" },
};

/** 一键下载并更新的结果 → 一句话结果条 */
function batchResult(r: ApplyUpdatesBatchResponse): FlowResult {
  const report = r.install_report;
  const diffs = report?.skipped_wording_diff_count ?? 0;
  const manual = r.pending_items.filter((p) => p.reason_code === "manual_file_selection" || p.reason_code === "free_account_manual").length;
  const review = r.pending_items.length - manual;
  let summary: string;
  if (r.game_running_download_only) summary = `游戏还开着：已下载 ${r.downloaded_count} 个，退出游戏后点右边的按钮装上。`;
  else if (r.auto_installed_count > 0) summary = `已更新 ${r.auto_installed_count} 个`;
  else if (r.downloaded_count > 0) summary = `已下载 ${r.downloaded_count} 个到待安装`;
  else if (r.pending_items.length === 0) summary = "都已经是最新的了";
  else summary = "这次没有能自动装的";
  if (!r.game_running_download_only) {
    const extra: string[] = [];
    if (review > 0) extra.push(`${review} 个需要你确认`);
    const manualFile = r.pending_items.filter((p) => p.reason_code === "manual_file_selection").length;
    if (manualFile > 0) extra.push(`${manualFile} 个需手动选文件`);
    if (manual - manualFile > 0) extra.push(`${manual - manualFile} 个要在 N 网点下载`);
    if (r.download_failed_count > 0) extra.push(`${r.download_failed_count} 个没下载成功`);
    if (extra.length) summary += `，另有 ${extra.join("、")}`;
    summary += "。";
  }
  return {
    summary,
    tone: r.game_running_download_only || r.pending_items.length || r.download_failed_count || diffs ? "warning" : "success",
    jobId: r.install_job_id,
    jobIds: r.install_job_ids?.length ? r.install_job_ids : r.install_job_id ? [r.install_job_id] : [],
    report,
    pending: r.pending_items,
    installLater: r.game_running_download_only && r.downloaded_count > 0,
  };
}

function installResult(r: InstallJobReport): FlowResult {
  const bad = r.blocked_count + r.error_count;
  const summary = r.dry_run
    ? `模拟完成：${r.installed_count} 个可以装${bad ? `，${bad} 个会被拦下` : ""}（还没真的装）。`
    : `已装好 ${r.installed_count} 个${bad ? `，${bad} 个没装上` : ""}。`;
  return { summary, tone: bad ? "warning" : r.dry_run ? "neutral" : "success", jobId: r.dry_run ? null : r.job_id, jobIds: r.dry_run ? [] : [r.job_id], report: r, pending: [], installLater: false, dryRun: r.dry_run };
}

export default function UpdatesStagingPage() {
  const { overview, settings, version, bump, bumpLooks, openSuite, gameRunning } = useApp();
  const toast = useToast();
  const queue = useAsync(() => api.getUpdateQueue(), [version]);
  const staging = useAsync(() => api.listStaging(), [version]);
  const suites = useAsync(() => api.listSuites({ sort: "name" }), [version]);
  const [focusKey, setFocusKey] = useState<string | null>(null);
  // 结果条在离开页面后仍保留，直到玩家点关闭（重启管家后不保留）
  const result = useFlowResult();
  const setResult = setFlowResult;
  const [busy, setBusy] = useState<string | null>(null);
  const [menu, setMenu] = useState(false);
  const [nxmOpen, setNxmOpen] = useState(false);
  const [nxmUrl, setNxmUrl] = useState("");
  const [showDisabled, setShowDisabled] = useState(false);
  const [strategy, setStrategy] = useState<I18nStrategy | null>(null);
  const strat = strategy ?? settings?.default_i18n_strategy ?? "merge_missing";
  const premium = overview?.nexus_account_mode === "premium";
  const readyRef = useRef<HTMLDivElement>(null);

  useIntent("updates", (i) => {
    setFocusKey(i.suiteKey ?? null);
    if (i.tab === "staging") window.setTimeout(() => readyRef.current?.scrollIntoView({ block: "start", behavior: "smooth" }), 120);
  });

  const suiteMap = useMemo(() => new Map((suites.data?.items ?? []).map((s) => [s.suite_key, s])), [suites.data]);
  const disabled = (i: QueueItem) => suiteMap.get(i.suite_key)?.enabled_state === "disabled";
  const items = queue.data?.items ?? [];
  const active = items.filter((i) => !i.deferred_until_translation);
  const deferred = items.filter((i) => i.deferred_until_translation);
  const hiddenDisabled = active.filter(disabled);
  const shownActive = showDisabled ? active : active.filter((i) => !disabled(i));
  const updatable = active.filter((i) => i.update_kind !== "unofficial").length;
  const unofficialCount = active.filter((i) => i.update_kind === "unofficial").length;

  const stages = (staging.data?.items ?? []).filter((i) => i.status !== "installed");
  // V1.5 P.4：Portraiture 立绘包一定要玩家在卡片上点确认，所以一直放在「需要你确认」里
  const review = stages.filter((i) => i.status !== "ready" || i.direct_cn_warning || (i.sub_targets?.length ?? 0) > 0 || (i.role === "portraiture_pack" && !!i.portraiture_pack));
  const ready = stages.filter((i) => !review.includes(i));
  const categories = (overview?.categories ?? []).map((c) => c.name);

  useEffect(() => {
    if (!focusKey || !queue.data) return;
    const t = window.setTimeout(() => document.querySelector(`[data-queue-key="${CSS.escape(focusKey)}"]`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 80);
    return () => window.clearTimeout(t);
  }, [focusKey, queue.data]);

  const run = async (key: string, fn: () => Promise<void>) => {
    setBusy(key);
    try {
      await fn();
    } finally {
      setBusy(null);
    }
  };

  const updateAll = (downloadOnly: boolean) =>
    run(downloadOnly ? "download" : "update", async () => {
      setMenu(false);
      try {
        const r = await api.applyUpdatesBatch({ download_only: downloadOnly, i18n_strategy: strat });
        setResult(
          downloadOnly
            ? { summary: `已下载 ${r.downloaded_count} 个到待安装${r.pending_items.length ? `，另有 ${r.pending_items.length} 个需要你处理` : ""}，在下面确认后装上。`, tone: "neutral", jobId: null, report: null, pending: r.pending_items, installLater: false }
            : batchResult(r),
        );
        bump();
      } catch (e) {
        toast.error("没能更新", e);
      }
    });

  const install = (ids: string[], key: string, allowDirect = false, dry = false) =>
    run(key, async () => {
      if (!ids.length) return;
      try {
        const r = await api.applyStaging({ stage_ids: ids, dry_run: dry, allow_direct_cn_overwrite: allowDirect, i18n_strategy: strat });
        setResult(installResult(r));
        if (!dry) bump();
      } catch (e) {
        toast.error(dry ? "模拟没成功" : "没装上", e);
      }
    });

  const remove = async (it: StagingItem) => {
    try {
      await api.removeStagingItem({ stage_id: it.stage_id });
      bump();
    } catch (e) {
      toast.error("移除失败", e);
    }
  };

  const defer = async (i: QueueItem, v: boolean) => {
    try {
      await api.setSuiteDefer({ suite_key: i.suite_key, deferred: v });
      bump();
    } catch (e) {
      toast.error("没能设置", e);
    }
  };

  const pick = () =>
    run("pick", async () => {
      const paths = await pickArchiveFiles();
      if (paths.length === 0) {
        if (!isTauriRuntime()) toast.info("浏览器预览模式", "原生文件选择器仅在桌面版可用，可直接把压缩包拖入窗口。");
        return;
      }
      try {
        const r = await api.stageArchivePaths({ paths, default_category: settings?.default_new_mod_category ?? null });
        toast.success(`已导入 ${r.length} 个压缩包`);
        bump();
      } catch (e) {
        toast.error("导入失败", e);
      }
    });
  const scanDl = () =>
    run("scan", async () => {
      try {
        const r = await api.scanDownloadsFolder({ folder: null, days: 7 });
        toast.success(r.length ? `从下载文件夹找到 ${r.length} 个新压缩包` : "下载文件夹里没有新的模组压缩包");
        bump();
      } catch (e) {
        toast.error("没能读取下载文件夹", e);
      }
    });
  const toggleNxm = () =>
    run("nxm", async () => {
      try {
        const r = overview?.nxm_registered ? await api.unregisterNxmProtocol() : await api.registerNxmProtocol();
        toast.success(r.registered ? "N 网下载按钮会直接下到这里" : "已关闭 N 网下载按钮接管", r.message);
        bump();
      } catch (e) {
        toast.error("没能切换", e);
      }
    });
  const ingest = () =>
    run("ingest", async () => {
      try {
        const it = await api.ingestNxmUrl({ nxm_url: nxmUrl.trim() });
        toast.success("N 网下载已进入待安装", it.matched_suite_name ?? undefined);
        setNxmUrl("");
        setNxmOpen(false);
        bump();
      } catch (e) {
        toast.error("这个链接没能导入", e);
      }
    });

  const markWaiting = async (i: QueueItem, sourceId: string | null, fileId: number | null) => {
    if (premium || !sourceId) return;
    try {
      await api.markQueueDownloadWaiting({ source_type: "nexus", source_id: sourceId, file_id: fileId, suite_key: i.suite_key, status: "waiting_browser" });
      queue.reload();
    } catch {
      /* 只是进度提示，失败不打扰 */
    }
  };

  if (queue.error && !queue.data) return <ErrorState error={queue.error} onRetry={queue.reload} />;

  const rows = (list: QueueItem[]) =>
    TIER_ORDER.map((tier) => {
      const g = list.filter((i) => i.priority_tier === tier);
      if (!g.length) return null;
      const meta = PRIORITY[tier];
      return (
        <section key={tier} className="mb-4">
          <div className="mb-2 flex items-baseline gap-2 px-1">
            <h3 className="text-title3 font-semibold text-ink">{meta.groupTitle}</h3>
            <span className="num text-caption text-ink-3">{g.length}</span>
            <span className="min-w-0 truncate text-caption text-ink-4">{meta.groupHint}</span>
          </div>
          <div className="card divide-y divide-sep">
            {g.map((i) => (
              <QueueRow
                key={i.suite_key}
                item={i}
                premium={premium}
                suite={suiteMap.get(i.suite_key)}
                focused={focusKey === i.suite_key}
                onOpen={() => openSuite(i.suite_key)}
                onDefer={(v) => defer(i, v)}
                onWaiting={(sid, fid) => markWaiting(i, sid, fid)}
              />
            ))}
          </div>
        </section>
      );
    });

  return (
    <>
      <ViewHeader title="更新与安装" description="点一下就能把能更新的都装好；拿不准的会停下来问你，装坏了也能撤销" />
      <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-8 pt-1 pb-8">
        {/* 主操作 */}
        <div className="card mb-4 px-5 py-4">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
            <div className="min-w-[220px] flex-1">
              <p className="text-title3 font-semibold text-ink">
                {queue.data ? (
                  <>
                    <span className="num">{formatNumber(updatable)}</span> 个模组有新版本
                  </>
                ) : (
                  "正在查有没有新版本…"
                )}
              </p>
              <p className="mt-0.5 text-footnote text-ink-3">{premium ? "N 网会员：能确定的会直接下载并装好。" : "N 网免费账号：GitHub 上的会自动装，N 网的会标出来，在网页上点一下下载。"}</p>
              {unofficialCount > 0 && <p className="text-footnote text-ink-2">另有 {unofficialCount} 个只有非官方修复版，需要手动下载。</p>}
            </div>
            <div className="relative flex shrink-0">
              <Button
                size="lg"
                variant="primary"
                className="rounded-r-none"
                icon={<ArrowDownToLine className="size-4" />}
                loading={busy === "update"}
                disabled={!queue.data || updatable === 0 || !!busy}
                onClick={() => updateAll(false)}
                data-testid="update-all"
              >
                下载并更新（{updatable} 个）
              </Button>
              <Button
                size="lg"
                variant="primary"
                className="rounded-l-none border-l border-on-accent/25 px-2.5"
                aria-label="更多更新方式"
                aria-expanded={menu}
                disabled={!queue.data || updatable === 0 || !!busy}
                onClick={() => setMenu((v) => !v)}
                data-testid="update-more"
              >
                <ChevronDown className="size-4" />
              </Button>
              <Popover open={menu} onClose={() => setMenu(false)} anchorClass="right-0 top-full mt-2" className="w-[280px]">
                <Menu label="更多更新方式">
                  <MenuItem icon={<FileArchive />} hint="只下载，不装；在下面确认后再装" onClick={() => updateAll(true)}>
                    仅下载到待安装
                  </MenuItem>
                </Menu>
              </Popover>
            </div>
          </div>
          {gameRunning && <p className="mt-2 text-footnote text-warning">游戏正在运行：现在点只会下载，退出游戏后再装。</p>}
          {/* 工具条：导入 / N 网 */}
          <div className="mt-3 flex flex-wrap items-center gap-1.5 border-t border-sep pt-3" role="toolbar" aria-label="导入压缩包">
            <Button size="sm" variant="ghost" icon={<FileArchive className="size-3.5" />} loading={busy === "pick"} onClick={pick} title="也可以直接把 .zip / .7z / .rar 拖进窗口">
              选择压缩包
            </Button>
            <Button size="sm" variant="ghost" icon={<FolderSearch className="size-3.5" />} loading={busy === "scan"} onClick={scanDl}>
              从下载文件夹找
            </Button>
            <div className="relative">
              <Button size="sm" variant="ghost" icon={<Link2 className="size-3.5" />} onClick={() => setNxmOpen((v) => !v)} aria-expanded={nxmOpen}>
                粘贴 N 网链接
              </Button>
              <Popover open={nxmOpen} onClose={() => setNxmOpen(false)} className="w-[min(440px,80vw)] p-3">
                <form
                  className="flex gap-1.5"
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (nxmUrl.trim()) ingest();
                  }}
                >
                  <Input mono fieldSize="sm" aria-label="N 网下载链接" placeholder="nxm://stardewvalley/mods/…" value={nxmUrl} onChange={(e) => setNxmUrl(e.target.value)} />
                  <Button size="sm" variant="tinted" type="submit" disabled={!nxmUrl.trim()} loading={busy === "ingest"}>
                    导入
                  </Button>
                </form>
              </Popover>
            </div>
            <Button size="sm" variant="ghost" loading={busy === "nxm"} onClick={toggleNxm} title="在 N 网点「Mod Manager Download」时，直接下载到这里">
              <span className={cx("size-2 shrink-0 rounded-full", overview?.nxm_registered ? "bg-accent" : "bg-ink-4")} />
              N 网下载按钮：{overview?.nxm_registered ? "已接管" : "未接管"}
            </Button>
            <span className="flex-1" />
            <details className="group relative text-footnote">
              <summary className="flex cursor-pointer list-none items-center gap-1 rounded-ctl px-2 py-1.5 text-ink-2 select-none hover:bg-fill">
                <SlidersHorizontal className="size-3.5" />
                高级选项
              </summary>
              <div className="material-float absolute right-0 z-30 mt-1 w-[min(360px,80vw)] space-y-2.5 rounded-card p-3 shadow-float">
                <label className="block text-caption text-ink-3">
                  汉化怎么处理
                  <Select fieldSize="sm" className="mt-1 w-full" value={strat} onChange={(e) => setStrategy(e.target.value as I18nStrategy)}>
                    {(Object.keys(I18N_STRATEGY) as I18nStrategy[]).map((k) => (
                      <option key={k} value={k}>
                        {I18N_STRATEGY[k].label}
                      </option>
                    ))}
                  </Select>
                  <span className="mt-1 block">{I18N_STRATEGY[strat].hint}</span>
                </label>
                <Button size="sm" variant="secondary" icon={<FlaskConical className="size-3.5" />} disabled={ready.length === 0} loading={busy === "dry"} onClick={() => install(ready.map((i) => i.stage_id), "dry", false, true)}>
                  先模拟一遍（{ready.length} 个已下载的）
                </Button>
              </div>
            </details>
          </div>
        </div>

        {result && <ResultBar result={result} onClose={() => setResult(null)} installing={busy === "later"} onInstallNow={() => install(ready.map((i) => i.stage_id), "later")} />}

        {/* 需要你确认 */}
        {review.length > 0 && (
          <section className="mb-5" data-testid="review-section">
            <h2 className="mb-2 px-1 text-title3 font-semibold text-ink">
              有 <span className="num">{review.length}</span> 项需要你确认
            </h2>
            <ul className="space-y-3">
              {review.map((it) =>
                it.role === "portraiture_pack" && it.portraiture_pack ? (
                  <PortraiturePackCard
                    key={it.stage_id}
                    it={it}
                    onChanged={staging.reload}
                    onConfirmInstall={async () => {
                      await install([it.stage_id], it.stage_id);
                      bumpLooks();
                    }}
                    onRemove={() => remove(it)}
                    busy={busy === it.stage_id}
                  />
                ) : (it.sub_targets?.length ?? 0) > 0 ? (
                  <CollectionCard
                    key={it.stage_id}
                    it={it}
                    suites={suites.data?.items ?? []}
                    onChanged={staging.reload}
                    onInstall={async () => install([it.stage_id], it.stage_id)}
                    onRemove={() => remove(it)}
                    busy={busy}
                  />
                ) : (
                  <ReviewCard
                    key={it.stage_id}
                    it={it}
                    suites={suites.data?.items ?? []}
                    categories={categories}
                    onChanged={staging.reload}
                    onInstall={(allow) => install([it.stage_id], it.stage_id, allow)}
                    onRemove={() => remove(it)}
                    busy={busy === it.stage_id}
                  />
                ),
              )}
            </ul>
          </section>
        )}

        {/* 可立即更新 */}
        <h2 className="mb-2 px-1 text-title3 font-semibold text-ink">
          可立即更新
        </h2>
        <div ref={readyRef}>
          {ready.length > 0 && (
            <section className="card mb-4" data-testid="ready-section">
              <div className="flex flex-wrap items-center gap-2 border-b border-sep px-5 py-2.5">
                <PackageCheck className="size-4 shrink-0 text-ink-3" />
                <p className="min-w-0 flex-1 text-footnote font-semibold text-ink">
                  已下载好，等你装（<span className="num">{ready.length}</span> 个）
                </p>
                <Button size="sm" variant="tinted" loading={busy === "ready"} disabled={gameRunning} onClick={() => install(ready.map((i) => i.stage_id), "ready")}>
                  全部装上
                </Button>
              </div>
              <ul className="divide-y divide-sep">
                {ready.map((it) => (
                  <ReadyRow key={it.stage_id} it={it} busy={busy === it.stage_id} onInstall={() => install([it.stage_id], it.stage_id)} onRemove={() => remove(it)} />
                ))}
              </ul>
            </section>
          )}
        </div>
        {!queue.data ? (
          <LoadingBlock rows={6} />
        ) : shownActive.length === 0 && ready.length === 0 ? (
          <EmptyState icon={<CircleCheck className="size-5" />} title="所有模组都是最新的" description="可以点右上角「检查更新」再查一次" />
        ) : (
          rows(shownActive)
        )}
        {hiddenDisabled.length > 0 && (
          <label className="mb-4 flex w-fit items-center gap-2 px-1 text-footnote text-ink-2" data-testid="toggle-disabled">
            <Switch size="sm" checked={showDisabled} onChange={setShowDisabled} label="显示已停用的模组" />
            显示已停用的模组（<span className="num">{hiddenDisabled.length}</span> 个，默认不显示）
          </label>
        )}

        {/* 已暂缓 */}
        {deferred.length > 0 && (
          <details className="group mt-2" data-testid="deferred-section">
            <summary className="flex cursor-pointer list-none items-center gap-2 px-1 py-2 text-callout font-semibold text-ink-2 select-none hover:text-ink">
              <PauseCircle className="size-4" />
              已暂缓（<span className="num">{deferred.length}</span> 个，一键更新会跳过）
              <ChevronDown className="size-4 transition-transform [details:not([open])_&]:-rotate-90" />
            </summary>
            <div className="mt-2">{rows(deferred)}</div>
          </details>
        )}
      </div>
    </>
  );
}

function QueueRow({
  item: i,
  premium,
  suite,
  onOpen,
  onDefer,
  onWaiting,
  focused,
}: {
  item: QueueItem;
  premium: boolean;
  suite?: ModSuite;
  onOpen: () => void;
  onDefer: (v: boolean) => void;
  onWaiting: (sourceId: string | null, fileId: number | null) => void;
  focused?: boolean;
}) {
  const dual = DUAL_TRACK[i.dual_track_status];
  const via = i.auto_download_via;
  const dl = !premium ? DL_STATUS[i.download_status ?? "idle"] : null;
  const off = suite?.enabled_state === "disabled";
  return (
    <div data-queue-key={i.suite_key} className={cx("flex items-start gap-3.5 px-5 py-3.5 transition-colors", focused && "bg-accent-soft ring-2 ring-accent ring-inset")}>
      <button type="button" onClick={onOpen} className={cx(off && "opacity-50 grayscale")}>
        <ModAvatar suite={{ suite_key: i.suite_key, display_name: i.display_name, category: i.category }} size="md" />
      </button>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5">
          <button type="button" onClick={onOpen} className="max-w-full min-w-0 truncate text-body font-medium text-ink hover:underline" title={i.display_name}>
            {i.display_name}
          </button>
          {off && <Badge size="xs" plain>已停用</Badge>}
          {dl && (
            <span data-testid="dl-status" className="contents">
              <Badge size="xs" tone={dl.tone} dot>
                {dl.label}
              </Badge>
            </span>
          )}
          {dual.tone !== "neutral" || i.dual_track_status === "translation_only_update" ? (
            <Badge size="xs" tone={dual.tone} title={dual.hint}>
              {dual.label}
            </Badge>
          ) : null}
          {i.direct_cn_risk && (
            <Badge size="xs" tone="danger" icon={<ShieldAlert className="size-3" />} title="汉化直接改在原文件里，更新本体会把中文覆盖掉">
              汉化会被覆盖
            </Badge>
          )}
          {i.update_kind === "unofficial" && (
            <Badge size="xs" tone="warning" icon={<Wrench className="size-3" />} title="作者没有更新，这是别人做的非官方修复版（来自 SMAPI 官方兼容列表），需要手动下载">
              非官方修复版
            </Badge>
          )}
          {via === "github" && <Badge size="xs" plain icon={<Github className="size-3" />}>可自动下载</Badge>}
          {via === "nexus_premium" && <Badge size="xs" plain>会员可直下</Badge>}
          {via === "nxm_manual" && <Badge size="xs" plain>需在 N 网点下载</Badge>}
        </div>
        <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-caption">
          <span className="flex items-center gap-1 text-ink-3">
            版本 <VersionJump from={i.installed_version} to={i.latest_version} />
          </span>
          <span className="text-ink-4">{i.category}</span>
          {i.update_kind === "unofficial" && i.unofficial_url ? (
            <button type="button" onClick={() => openExternalUrl(i.unofficial_url!)} className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline" title={i.unofficial_url}>
              <ExternalLink className="size-3" />
              打开修复版下载页
            </button>
          ) : (
            (i.base_direct_file_url || i.base_url) && (
              <button
                type="button"
                onClick={() => {
                  void openExternalUrl(i.base_direct_file_url ?? i.base_url!);
                  if (via === "nxm_manual") onWaiting(i.nexus_mod_id, i.base_file_id);
                }}
                className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline"
              >
                <ExternalLink className="size-3" />
                去 N 网下载
              </button>
            )
          )}
        </div>
        {i.translation_links.length > 0 && (
          <div className="mt-1.5 space-y-1">
            {i.translation_links.map((t) => {
              const lag = !!t.latest_version && t.latest_version !== t.installed_version;
              const manual = !!t.needs_manual_file_selection;
              return (
                <div key={t.pairing_id}>
                  <div className="flex flex-wrap items-center gap-2 text-caption">
                    <span className="text-ink-4">└ 配套汉化</span>
                    <SourcePill source={t.source_type} />
                    <span className="min-w-0 truncate text-ink-2" title={t.name}>{t.name}</span>
                    <VersionJump from={t.installed_version} to={t.latest_version} tone="warning" />
                    {!lag && <span className="text-caption text-warning">（汉化还没出新版）</span>}
                    {manual ? (
                      <>
                        <span data-testid="manual-file" className="contents">
                          <Badge size="xs" tone="warning" title={t.manual_selection_reason ?? "作者没把汉化放在主文件里，要你在文件页自己挑"}>
                            需手动选文件
                          </Badge>
                        </span>
                        <button
                          type="button"
                          onClick={() => {
                            void openExternalUrl(withFilesTab(t.url));
                            onWaiting(t.source_id, null);
                          }}
                          className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline"
                        >
                          <ExternalLink className="size-3" />
                          去 N 网文件页
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        onClick={() => {
                          void openExternalUrl(t.direct_file_url ?? t.url);
                          if (t.source_type === "nexus") onWaiting(t.source_id, t.file_id);
                        }}
                        className="inline-flex items-center gap-1 text-caption font-medium text-accent-ink hover:underline"
                      >
                        <ExternalLink className="size-3" />
                        下载汉化
                      </button>
                    )}
                  </div>
                  {t.changelog_note?.trim() && (
                    <p className="mt-0.5 ml-[42px] flex w-fit max-w-[calc(100%-42px)] items-center gap-1 rounded-xs bg-fill px-1.5 py-0.5 text-caption text-ink-2" title={t.changelog_note} data-testid="translation-changelog-note">
                      <MessageSquareText className="size-3 shrink-0" />
                      <span className="line-clamp-1">{t.changelog_note}</span>
                    </p>
                  )}
                </div>
              );
            })}
          </div>
        )}
        {i.update_kind === "unofficial" && <p className="mt-1 text-caption text-ink-3">作者本人没出新版；这个修复版由社区制作，装之前建议先备份存档。</p>}
        {i.update_kind !== "unofficial" && i.latest_version && i.latest_version !== i.installed_version && <QueueChangelogPanel key={`${i.suite_key}@${i.latest_version}`} item={i} />}
      </div>
      <label className="flex shrink-0 items-center gap-1.5 pt-1 text-footnote text-ink-3" title="开着的话先不更新，等汉化出了新版再一起更新">
        等汉化再更新
        <Switch size="sm" checked={i.deferred_until_translation} onChange={onDefer} />
      </label>
    </div>
  );
}
