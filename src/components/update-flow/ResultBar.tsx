// 一键更新 / 安装后的内联结果条：一句话结果 +「查看详情」「撤销」，不再强弹全屏报告。
import { useMemo, useState, useSyncExternalStore } from "react";
import { CircleAlert, CircleCheck, ExternalLink, Languages, PackageCheck, RotateCcw, ShieldAlert, X } from "lucide-react";
import type { I18nWordingDiffItem, InstallJobReport, PendingReviewSummary } from "../../lib/ipc-types";
import { api, openExternalUrl } from "../../lib/tauri-bridge";
import { useApp } from "../../lib/app-context";
import { cx, formatNumber } from "../../lib/format";
import { STAGE_ROLE } from "../../lib/labels";
import { Modal, ModalIcon, useToast } from "../overlays";
import { Badge, Button } from "../ui";
import { cleanFilename } from "./names";

export interface FlowResult {
  /** 一句话结果 */
  summary: string;
  tone: "success" | "warning" | "neutral";
  jobId: string | null;
  /** 这一批的全部事务（一键更新退回逐项装时会有多个）；撤销时一起撤 */
  jobIds?: string[];
  /** 已经撤销过（离开页面再回来也保持） */
  undone?: boolean;
  report: InstallJobReport | null;
  pending: PendingReviewSummary[];
  /** 游戏开着，只下载了，退出游戏后点这里装 */
  installLater: boolean;
  dryRun?: boolean;
}

const PENDING_LABEL: Record<string, string> = {
  manual_file_selection: "需手动选文件",
  free_account_manual: "要在 N 网点下载",
  needs_review: "需要你确认",
  sub_target_conflict: "需要你确认",
  direct_cn_warning: "会覆盖现有汉化",
  game_running: "游戏开着，没装",
  download_error: "没下载成功",
  install_error: "没装上，留在待安装",
};

// 结果条保留到玩家手动关掉为止：存在模块级变量里，切到别的页面再回来还在；重启管家后不保留。
let kept: FlowResult | null = null;
const subs = new Set<() => void>();
export function setFlowResult(r: FlowResult | null | ((prev: FlowResult | null) => FlowResult | null)) {
  kept = typeof r === "function" ? r(kept) : r;
  subs.forEach((f) => f());
}
export function useFlowResult(): FlowResult | null {
  return useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    () => kept,
  );
}

/** 这一批要撤的事务：优先用全部事务号，旧数据只有第一个 */
export function batchJobIds(r: FlowResult): string[] {
  if (r.jobIds?.length) return r.jobIds;
  return r.jobId ? [r.jobId] : [];
}

export function ResultBar({
  result,
  onClose,
  onInstallNow,
  installing,
}: {
  result: FlowResult;
  onClose: () => void;
  onInstallNow: () => void;
  installing: boolean;
}) {
  const { bump, gameRunning } = useApp();
  const toast = useToast();
  const [details, setDetails] = useState(false);
  const [undoing, setUndoing] = useState(false);
  const undone = !!result.undone;
  const ids = batchJobIds(result);
  const diffs = useMemo(() => (result.report?.results ?? []).flatMap((r) => r.wording_diffs ?? []), [result.report]);
  // 需手动选文件的逐条列出（绝不静默跳过）；免费账号要在网页上点下载的合并成一句，队列每行都有按钮
  const manual = result.pending.filter((p) => p.reason_code === "manual_file_selection");
  const freeCount = result.pending.filter((p) => p.reason_code === "free_account_manual").length;
  const undo = async () => {
    if (!ids.length) return;
    setUndoing(true);
    try {
      // 一起撤这一批的全部事务（从最晚的一次往前撤）
      const r = await api.rollbackJobs({ job_ids: ids });
      if (r.failed_job_id) {
        const left = r.remaining.length;
        toast.warning(r.rolled_back.length ? `撤销了 ${r.rolled_back.length} 次，还有 ${left} 次没撤` : "没能撤销", r.message || "可以在「后悔药」里逐条撤销");
      } else {
        toast.success("已撤销这次更新", ids.length > 1 ? `这一批的 ${ids.length} 次安装都撤掉了，模组恢复到更新前的样子` : "模组已恢复到更新前的样子");
        setFlowResult((prev) => (prev === result ? { ...result, undone: true } : prev));
      }
      bump();
    } catch (e) {
      toast.error("没能撤销", e);
    } finally {
      setUndoing(false);
    }
  };
  const Icon = result.tone === "success" ? CircleCheck : result.tone === "warning" ? CircleAlert : PackageCheck;
  return (
    <section
      className={cx("mb-4 rounded-card px-4 py-3", result.tone === "success" ? "bg-accent-soft" : result.tone === "warning" ? "bg-warning-soft" : "bg-fill")}
      data-testid="result-bar"
      aria-live="polite"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <Icon className={cx("size-5 shrink-0", result.tone === "success" ? "text-accent-ink" : result.tone === "warning" ? "text-warning" : "text-ink-3")} />
        <p className="min-w-[200px] flex-1 text-callout font-medium break-words text-ink" data-testid="result-summary">
          {undone ? "已撤销这次更新，模组恢复到了更新前的样子。" : result.summary}
        </p>
        <div className="flex shrink-0 flex-wrap items-center gap-1.5">
          {result.installLater && (
            <Button size="sm" variant="primary" loading={installing} disabled={gameRunning} title={gameRunning ? "先退出游戏" : undefined} onClick={onInstallNow}>
              {gameRunning ? "退出游戏后点这里装" : "现在装上"}
            </Button>
          )}
          {result.report && (
            <Button size="sm" variant="secondary" onClick={() => setDetails(true)} data-testid="result-details">
              查看详情
            </Button>
          )}
          {ids.length > 0 && !undone && !result.dryRun && (
            <Button size="sm" variant="ghost" icon={<RotateCcw className="size-3.5" />} loading={undoing} disabled={gameRunning} onClick={undo} data-testid="result-undo">
              撤销
            </Button>
          )}
          <button type="button" aria-label="关闭结果" onClick={onClose} className="rounded-full p-1 text-ink-3 hover:bg-fill-2 hover:text-ink">
            <X className="size-4" />
          </button>
        </div>
      </div>
      {!undone && diffs.length > 0 && (
        <p className="mt-1.5 flex flex-wrap items-center gap-x-2 pl-8 text-footnote text-ink-2" data-testid="wording-diff-note">
          <Languages className="size-3.5 shrink-0 text-ink-3" />
          新版有 <b className="num">{diffs.length}</b> 条不同措辞，未采用（保留了你的中文）
          <Button size="xs" variant="link" onClick={() => setDetails(true)}>
            对比一下
          </Button>
        </p>
      )}
      {!undone && freeCount > 0 && (
        <p className="mt-1.5 pl-8 text-footnote text-ink-2" data-testid="result-free">
          N 网上的 <b className="num">{freeCount}</b> 个需要你在网页上点「Mod Manager Download」：在下面每一行点「去 N 网下载」，下好会自动出现在这里。
        </p>
      )}
      {manual.length > 0 && (
        <ul className="mt-2 space-y-1 pl-8" data-testid="result-manual">
          {manual.slice(0, 6).map((p, idx) => (
            <li key={`${p.suite_key}-${idx}`} className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-footnote">
              <Badge size="xs" tone="warning">
                {PENDING_LABEL[p.reason_code] ?? "需要你处理"}
              </Badge>
              <span className="min-w-0 truncate font-medium text-ink" title={p.display_name}>
                {p.display_name}
              </span>
              <span className="min-w-0 flex-1 truncate text-ink-3" title={p.reason}>
                {p.reason}
              </span>
              {p.url && (
                <Button size="xs" variant="secondary" icon={<ExternalLink className="size-3" />} onClick={() => openExternalUrl(withFilesTab(p.url!))}>
                  去 N 网文件页
                </Button>
              )}
            </li>
          ))}
          {manual.length > 6 && <li className="text-caption text-ink-3">还有 {manual.length - 6} 项，在下面的列表里都标出来了</li>}
        </ul>
      )}
      {result.report && <DetailsModal open={details} onClose={() => setDetails(false)} report={result.report} diffs={diffs} />}
    </section>
  );
}

/** N 网模组页 → 文件页 */
export function withFilesTab(url: string) {
  if (!/nexusmods\.com\/stardewvalley\/mods\/\d+/i.test(url) || /tab=files/.test(url)) return url;
  return url + (url.includes("?") ? "&" : "?") + "tab=files";
}

function DetailsModal({ open, onClose, report, diffs }: { open: boolean; onClose: () => void; report: InstallJobReport; diffs: I18nWordingDiffItem[] }) {
  const ok = report.blocked_count + report.error_count === 0;
  return (
    <Modal
      open={open}
      onClose={onClose}
      width="max-w-2xl"
      icon={<ModalIcon tone={ok ? "accent" : "warning"}>{ok ? <PackageCheck className="size-4" /> : <ShieldAlert className="size-4" />}</ModalIcon>}
      title={report.dry_run ? "模拟结果（还没真的装）" : "这次装了什么"}
      subtitle={report.dry_run ? "只是试一遍，没有改动任何文件" : "装之前已自动备份，装坏了可以在结果条上点「撤销」"}
      footer={
        <Button variant="primary" onClick={onClose}>
          知道了
        </Button>
      }
    >
      <div className="mb-3 grid grid-cols-3 gap-2">
        <Stat label={report.dry_run ? "可以装" : "已装好"} value={report.installed_count} />
        <Stat label="被拦下" value={report.blocked_count} tone={report.blocked_count ? "warning" : undefined} />
        <Stat label="出错" value={report.error_count} tone={report.error_count ? "danger" : undefined} />
      </div>
      <ul className="space-y-1.5">
        {report.results.map((r) => (
          <li key={r.stage_id} className="rounded-sm bg-fill px-3 py-2">
            <div className="flex min-w-0 items-center gap-2">
              {r.status === "installed" || r.status === "dry_run" ? (
                <CircleCheck className="size-4 shrink-0 text-success" />
              ) : r.status === "blocked" ? (
                <ShieldAlert className="size-4 shrink-0 text-warning" />
              ) : (
                <CircleAlert className="size-4 shrink-0 text-danger" />
              )}
              <Badge size="xs" tone={STAGE_ROLE[r.role]?.tone ?? "neutral"}>
                {STAGE_ROLE[r.role]?.label ?? "压缩包"}
              </Badge>
              <span className="min-w-0 truncate text-footnote font-medium text-ink" title={cleanFilename(r.filename)}>
                {cleanFilename(r.filename)}
              </span>
            </div>
            <p className="mt-1 pl-6 text-caption break-words text-ink-2">{r.message}</p>
            {(r.preserved_configs > 0 || r.merged_i18n_keys > 0) && (
              <p className="mt-0.5 pl-6 text-caption text-ink-3">
                {r.preserved_configs > 0 && <span>保留了 {r.preserved_configs} 个设置文件　</span>}
                {r.merged_i18n_keys > 0 && <span>保住了 {formatNumber(r.merged_i18n_keys)} 条中文</span>}
              </p>
            )}
          </li>
        ))}
      </ul>
      {diffs.length > 0 && <WordingDiffList diffs={diffs} jobId={report.job_id} />}
    </Modal>
  );
}

function Stat({ label, value, tone }: { label: string; value: number; tone?: "warning" | "danger" }) {
  return (
    <div className="rounded-card bg-fill px-3.5 py-2.5">
      <p className="text-caption text-ink-3">{label}</p>
      <p className={cx("num text-title2 font-semibold", tone === "warning" ? "text-warning" : tone === "danger" ? "text-danger" : "text-ink")}>{value}</p>
    </div>
  );
}

/** 新版措辞和你本地中文不一样的词条：逐条对比，可以逐条或全部采用新版 */
export function WordingDiffList({ diffs, jobId }: { diffs: I18nWordingDiffItem[]; jobId: string | null }) {
  const toast = useToast();
  const { bump } = useApp();
  const [adopted, setAdopted] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const keyOf = (d: I18nWordingDiffItem) => `${d.unique_id}|${d.file}|${d.key}`;
  const adopt = async (items: I18nWordingDiffItem[], tag: string) => {
    setBusy(tag);
    try {
      const r = await api.adoptI18nWording(
        tag === "all" && jobId ? { job_id: jobId } : { entries: items.map((d) => ({ unique_id: d.unique_id, file: d.file, key: d.key, new_zh: d.new_zh })) },
      );
      setAdopted((s) => new Set([...s, ...items.map(keyOf)]));
      toast.success(`已采用新版措辞 ${r.adopted_count} 条`);
      bump();
    } catch (e) {
      toast.error("没能采用新版措辞", e);
    } finally {
      setBusy(null);
    }
  };
  const left = diffs.filter((d) => !adopted.has(keyOf(d)));
  return (
    <section className="mt-4" data-testid="wording-diffs">
      <div className="mb-2 flex flex-wrap items-center gap-2">
        <Languages className="size-4 shrink-0 text-ink-3" />
        <h3 className="min-w-0 flex-1 text-callout font-semibold text-ink">新版有 {diffs.length} 条不同措辞，未采用（保留了你的中文）</h3>
        <Button size="xs" variant="secondary" loading={busy === "all"} disabled={left.length === 0} onClick={() => adopt(left, "all")} data-testid="adopt-all">
          全部采用新版措辞
        </Button>
      </div>
      <ul className="space-y-1.5">
        {diffs.map((d) => {
          const k = keyOf(d);
          const done = adopted.has(k);
          return (
            <li key={k} className="rounded-sm bg-fill px-3 py-2" data-testid="wording-diff">
              <div className="flex min-w-0 items-center gap-2">
                <span className="min-w-0 flex-1 truncate text-caption text-ink-3" title={d.suite_name ?? d.rel_path}>
                  {d.suite_name ?? d.rel_path}
                </span>
                {done ? (
                  <Badge size="xs" tone="accent">已采用新版</Badge>
                ) : (
                  <Button size="xs" variant="ghost" loading={busy === k} onClick={() => adopt([d], k)}>
                    采用新版
                  </Button>
                )}
              </div>
              {d.en_value && <p className="mt-0.5 text-caption break-words text-ink-4">英文原文：{d.en_value}</p>}
              <div className="mt-1 grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                <p className={cx("rounded-xs px-2 py-1 text-footnote break-words", done ? "bg-fill-2 text-ink-3 line-through" : "bg-surface text-ink")}>
                  <span className="mr-1 text-caption text-ink-3">你的：</span>
                  {d.kept_zh}
                </p>
                <p className={cx("rounded-xs px-2 py-1 text-footnote break-words", done ? "bg-accent-soft text-ink" : "bg-surface text-ink-2")}>
                  <span className="mr-1 text-caption text-ink-3">新版：</span>
                  {d.new_zh}
                </p>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
