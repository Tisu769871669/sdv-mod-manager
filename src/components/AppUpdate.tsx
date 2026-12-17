// V1.6 S 节：管家自更新界面（设置页「关于管家与版本更新」卡片 / 底部状态条新版本胶囊 / 更新说明弹窗）。
// 约定（docs/IPC_CONTRACT.md S.5）：
// - 前端只读 get_app_update_status 和 app_update_progress 事件；启动时的自动检查由后端按开关去做，
//   这里绝不发 check_app_update({ force: false })，只有玩家手动点「检查管家更新」才发 force: true。
// - 有新版只在底部状态条显示胶囊（should_prompt），不主动弹窗打断。
// - 更新说明是 GitHub Release 的 Markdown：逐行当纯文本显示（保留换行，去掉 ** 之类的标记），不拼 HTML。
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import {
  ArrowRight,
  CircleAlert,
  CircleArrowUp,
  CircleCheck,
  Download,
  ExternalLink,
  History,
  LoaderCircle,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  TriangleAlert,
  X,
} from "lucide-react";
import type { AppUpdateProgressPhase, AppUpdateStatus } from "../lib/ipc-types";
import { api, IpcError, isTauriRuntime, openExternalUrl, subscribeAppEvents } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { formatBeijing, formatBeijingDate, formatBytes } from "../lib/format";
import { errorMessage } from "../lib/errors";
import { Modal, ModalIcon, useConfirm, useToast } from "./overlays";
import { Button, ProgressBar, Switch } from "./ui";

const RELEASES_PAGE = "https://github.com/Tisu769871669/sdv-mod-manager/releases";

/* ══════════════════════════ 全局状态 ══════════════════════════ */

type Op = "check" | "download" | "apply" | "restart" | "rollback" | "skip";

interface UpdateError {
  op: Op;
  code: string | null;
  message: string;
  releasesUrl: string;
}

interface Progress {
  phase: AppUpdateProgressPhase;
  percent: number;
  done: number;
  total: number;
}

interface UpdateState {
  status: AppUpdateStatus | null;
  progress: Progress | null;
  busy: Op | null;
  error: UpdateError | null;
  open: boolean;
}

let state: UpdateState = { status: null, progress: null, busy: null, error: null, open: false };
const subs = new Set<() => void>();
function patch(p: Partial<UpdateState>) {
  state = { ...state, ...p };
  subs.forEach((f) => f());
}

export function useAppUpdate(): UpdateState {
  return useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    () => state,
  );
}

export const openAppUpdateDialog = () => patch({ open: true });

/** 纯本地读取（不联网）：设置页打开、游戏开关变化、收到进度事件时刷新 */
export async function refreshAppUpdateStatus() {
  try {
    patch({ status: await api.getAppUpdateStatus() });
  } catch {
    /* 读不到就保持原样：只影响提示，不影响别的功能 */
  }
}

function releasesUrlOf(err: unknown): string {
  const d = err instanceof IpcError ? (err.details as { releases_url?: unknown } | null | undefined) : null;
  const u = d && typeof d.releases_url === "string" ? d.releases_url : null;
  return u || state.status?.releases_page_url || RELEASES_PAGE;
}

function fail(op: Op, err: unknown) {
  patch({ error: { op, code: err instanceof IpcError ? err.code : null, message: errorMessage(err), releasesUrl: releasesUrlOf(err) } });
}

/* ══════════════════════════ 错误码 → 大白话 + 下一步 ══════════════════════════ */

interface Explained {
  title: string;
  next: string;
  retry?: "check" | "download";
  retryLabel?: string;
  openPage: boolean;
}

export function explainUpdateError(e: UpdateError): Explained {
  switch (e.code) {
    case "NETWORK_ERROR":
      return {
        title: "连不上 GitHub",
        next: "检查一下网络或代理，再点「重试」；一直不行就打开下载页，用浏览器下载新版。",
        retry: e.op === "download" ? "download" : "check",
        retryLabel: "重试",
        openPage: true,
      };
    case "APP_UPDATE_RATE_LIMITED":
      return { title: "GitHub 这会儿不让查了（查得太频繁）", next: "过半小时左右再试；着急的话打开下载页手动下载。", openPage: true };
    case "APP_UPDATE_DIR_NOT_WRITABLE":
      return {
        title: "管家所在的文件夹不能写入",
        next: "管家没法自己换掉程序文件。把整个管家文件夹挪到普通位置（比如 D 盘下的一个文件夹），或者打开下载页手动下载新版，替换旧的程序文件。",
        openPage: true,
      };
    case "APP_UPDATE_DIGEST_MISSING":
      return { title: "这个新版本缺少安全校验信息", next: "为了安全，管家不会自动安装它。请打开下载页手动下载。", openPage: true };
    case "APP_UPDATE_CHECKSUM_MISMATCH":
      return {
        title: "下载的安装包不完整或已损坏",
        next: "坏文件已经自动删掉了，现在用的管家不受影响。点「重新下载」再试一次；多次失败就打开下载页手动下载。",
        retry: "download",
        retryLabel: "重新下载",
        openPage: true,
      };
    case "APP_UPDATE_NOT_AVAILABLE":
      return { title: "已经是最新版本了", next: "不需要更新。", openPage: false };
    case "APP_UPDATE_BACKUP_MISSING":
      return {
        title: "找不到升级前的备份，没法回到上一版",
        next: "为了保护你现在的数据，管家什么都没改。真需要旧版的话，可以打开下载页手动下载。",
        openPage: true,
      };
    case "GAME_RUNNING":
      return { title: "星露谷正在运行", next: "先退出游戏，再来替换或回退管家。", openPage: false };
    case "JOB_RUNNING":
      return { title: "已经在下载了", next: "等这次下载完成就好，不用重复点。", openPage: false };
    default:
      return { title: e.op === "check" ? "没查到新版本信息" : "这一步没成功", next: e.message, openPage: true };
  }
}

/* ══════════════════════════ 操作 ══════════════════════════ */

function useUpdateActions() {
  const toast = useToast();
  const confirm = useConfirm();
  const { gameRunning } = useApp();
  const st = useAppUpdate();
  const running = gameRunning || !!st.status?.game_running;

  const check = async () => {
    patch({ busy: "check", error: null });
    try {
      // 只有玩家手动点才联网检查：force=true 不受自动检查开关和 6 小时间隔限制
      const s = await api.checkAppUpdate({ force: true });
      patch({ status: s });
      if (!s.has_update) toast.success(`当前已是最新版本（v${s.current_version}）`);
      else if (s.latest) toast.push({ tone: "accent", title: `发现新版本 v${s.latest.version}`, action: { label: "看看更新了什么", onClick: openAppUpdateDialog } });
    } catch (e) {
      fail("check", e);
      await refreshAppUpdateStatus();
    } finally {
      patch({ busy: null });
    }
  };

  const download = async () => {
    const latest = state.status?.latest;
    if (!latest) return;
    patch({ busy: "download", error: null, progress: { phase: "downloading", percent: 0, done: 0, total: latest.asset_size } });
    try {
      const r = await api.downloadAppUpdate({ version: latest.version });
      patch({ status: r.status });
    } catch (e) {
      const code = e instanceof IpcError ? e.code : null;
      // 玩家自己取消的：静默回到「立即更新」，不当成错误
      if (code !== "APP_UPDATE_CANCELLED") fail("download", e);
      await refreshAppUpdateStatus();
    } finally {
      patch({ busy: null, progress: null });
    }
  };

  const cancel = async () => {
    try {
      await api.cancelAppUpdateDownload();
    } catch (e) {
      toast.error("取消下载没成功", e);
    }
  };

  const restart = async () => {
    patch({ busy: "restart", error: null });
    try {
      const r = await api.restartApp();
      // 桌面版到这里进程已经退出；浏览器预览只是模拟一下
      if (!isTauriRuntime()) {
        await refreshAppUpdateStatus();
        patch({ open: false });
        toast.success("管家已重启（预览模式模拟）", r.message);
      }
    } catch (e) {
      fail("restart", e);
    } finally {
      patch({ busy: null });
    }
  };

  const applyAndRestart = async () => {
    patch({ busy: "apply", error: null });
    try {
      const r = await api.applyAppUpdate();
      patch({ status: r.status });
    } catch (e) {
      fail("apply", e);
      patch({ busy: null });
      await refreshAppUpdateStatus();
      return;
    }
    await restart();
  };

  const skip = async () => {
    const v = state.status?.latest?.version;
    if (!v) return;
    patch({ busy: "skip", error: null });
    try {
      const s = await api.skipAppUpdateVersion({ version: v });
      patch({ status: s, open: false });
      toast.success(`已跳过 v${v}`, "底部不再提醒这一版；以后出了更新的版本还会提醒你，也可以随时在「设置」里手动检查。");
    } catch (e) {
      toast.error("没能跳过这个版本", e);
    } finally {
      patch({ busy: null });
    }
  };

  const rollback = async () => {
    const s = state.status;
    if (!s?.can_rollback) return;
    const ver = s.rollback_version ? `v${s.rollback_version}` : "上一版";
    const ok = await confirm({
      title: `回到上一版管家（${ver}）？`,
      confirmText: "回到上一版",
      message: (
        <div className="space-y-2" data-testid="app-rollback-confirm">
          <p className="font-medium text-ink">升级后新增的后悔药记录和方案会回到升级前，Mods 和存档不受影响。</p>
          <p>管家程序和设置也会换回升级前自动备份的那一份。换好后重启管家就生效。</p>
        </div>
      ),
    });
    if (!ok) return;
    patch({ busy: "rollback", error: null });
    try {
      const r = await api.rollbackAppUpdate();
      patch({ status: r.status });
      toast.success(`已换回${r.restored_version ? ` v${r.restored_version}` : "上一版"}`, "重启管家后生效");
    } catch (e) {
      fail("rollback", e);
      await refreshAppUpdateStatus();
    } finally {
      patch({ busy: null });
    }
  };

  const openPage = (u?: string) => {
    void openExternalUrl(u || state.status?.releases_page_url || RELEASES_PAGE);
  };

  return { st, running, check, download, cancel, applyAndRestart, restart, skip, rollback, openPage };
}

/* ══════════════════════════ 启动时读状态 + 订阅事件 ══════════════════════════ */

/** 挂在根组件：读一次本地状态，订阅 app_update_progress，游戏开关变化时刷新；同时渲染更新说明弹窗 */
export function AppUpdateWatcher() {
  const { gameRunning } = useApp();
  useEffect(() => {
    void refreshAppUpdateStatus();
    let disposed = false;
    let unlisten: (() => void) | null = null;
    subscribeAppEvents((ev) => {
      if (ev.event_type !== "app_update_progress") return;
      const d = (ev.data && typeof ev.data === "object" ? ev.data : {}) as { phase?: AppUpdateProgressPhase; percent?: number; downloaded_bytes?: number; total_bytes?: number };
      const phase = d.phase;
      if (phase === "downloading" || phase === "verifying") {
        const total = d.total_bytes ?? ev.total;
        const done = d.downloaded_bytes ?? ev.current;
        const percent = phase === "verifying" ? 100 : (d.percent ?? (total > 0 ? (done / total) * 100 : 0));
        patch({ progress: { phase, percent, done, total } });
      } else if (phase && phase !== "checking" && phase !== "applying") {
        void refreshAppUpdateStatus();
      }
    }).then((u) => {
      if (disposed) u();
      else unlisten = u;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    void refreshAppUpdateStatus();
  }, [gameRunning]);
  return <AppUpdateDialog />;
}

/* ══════════════════════════ 更新说明（Markdown 当纯文本显示） ══════════════════════════ */

const SECTION_ZH: Record<string, string> = {
  added: "新增",
  changed: "改动",
  fixed: "修复",
  removed: "移除",
  deprecated: "即将移除",
  security: "安全",
  improved: "改进",
};

/** 去掉行内 Markdown 标记，只留文字（不生成任何 HTML） */
function plain(s: string): string {
  return s
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]*>/g, "")
    .replace(/(\*\*|__)(.+?)\1/g, "$2")
    .replace(/`([^`]+)`/g, "$1")
    .trim();
}

export function ReleaseNotes({ text }: { text: string }) {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  const out: ReactNode[] = [];
  lines.forEach((raw, i) => {
    const line = raw.trimEnd();
    if (!line.trim()) {
      out.push(<div key={i} className="h-1.5" aria-hidden />);
      return;
    }
    const h = line.match(/^\s*#{1,6}\s+(.*)$/);
    if (h) {
      const t = plain(h[1]);
      out.push(
        <p key={i} className="pt-1 text-footnote font-semibold text-ink">
          {SECTION_ZH[t.toLowerCase()] ?? t}
        </p>,
      );
      return;
    }
    const b = line.match(/^(\s*)[-*+]\s+(.*)$/);
    if (b) {
      out.push(
        <p key={i} className="flex items-start gap-2 text-footnote leading-relaxed text-ink-2" style={{ paddingLeft: Math.min(3, Math.floor(b[1].length / 2)) * 12 }}>
          <span className="mt-[8px] size-1.5 shrink-0 rounded-full bg-accent" />
          <span className="min-w-0 [overflow-wrap:anywhere]">{plain(b[2])}</span>
        </p>,
      );
      return;
    }
    out.push(
      <p key={i} className="text-footnote leading-relaxed [overflow-wrap:anywhere] text-ink-2">
        {plain(line)}
      </p>,
    );
  });
  return (
    <div className="space-y-1 select-text" data-testid="app-update-notes">
      {out}
    </div>
  );
}

/* ══════════════════════════ 小块：错误条 / 进度条 / 重启提示 ══════════════════════════ */

function ErrorBox({ err, onRetry, onOpenPage, onClose }: { err: UpdateError; onRetry: (k: "check" | "download") => void; onOpenPage: (u: string) => void; onClose: () => void }) {
  const x = explainUpdateError(err);
  return (
    <div role="alert" data-testid="app-update-error" data-code={err.code ?? ""} className="flex items-start gap-2.5 rounded-ctl bg-danger-soft px-3.5 py-3">
      <CircleAlert className="mt-0.5 size-4 shrink-0 text-danger" />
      <div className="min-w-0 flex-1">
        <p className="text-callout font-medium text-danger">{x.title}</p>
        <p className="mt-0.5 text-footnote leading-relaxed text-ink-2">{x.next}</p>
        {(x.retry || x.openPage) && (
          <div className="mt-2 flex flex-wrap gap-2">
            {x.retry && (
              <Button size="sm" variant="secondary" icon={<RefreshCw className="size-3.5" />} onClick={() => onRetry(x.retry!)}>
                {x.retryLabel}
              </Button>
            )}
            {x.openPage && (
              <Button size="sm" variant="secondary" icon={<ExternalLink className="size-3.5" />} onClick={() => onOpenPage(err.releasesUrl)}>
                打开下载页手动下载
              </Button>
            )}
          </div>
        )}
      </div>
      <button type="button" aria-label="关闭提示" className="grid size-6 shrink-0 place-items-center rounded-full text-ink-3 hover:bg-fill-2 hover:text-ink" onClick={onClose}>
        <X className="size-3.5" />
      </button>
    </div>
  );
}

function DownloadProgress({ p, onCancel }: { p: Progress; onCancel: () => void }) {
  const verifying = p.phase === "verifying";
  const pct = Math.max(0, Math.min(100, Math.round(p.percent)));
  return (
    <div className="rounded-ctl bg-fill px-3.5 py-3" data-testid="app-update-progress">
      <div className="mb-2 flex flex-wrap items-center gap-x-3 gap-y-1">
        <p className="flex min-w-0 flex-1 items-center gap-1.5 text-callout text-ink">
          <LoaderCircle className="size-4 shrink-0 animate-spin text-accent-ink" />
          <span className="min-w-0">{verifying ? "下载完了，正在核对文件是否完整…" : `正在下载新版 ${pct}%`}</span>
        </p>
        {!verifying && (
          <span className="num shrink-0 text-footnote text-ink-3">
            {formatBytes(p.done)} / {formatBytes(p.total)}
          </span>
        )}
        {!verifying && (
          <Button size="sm" variant="ghost" icon={<X className="size-3.5" />} onClick={onCancel} data-testid="app-update-cancel">
            取消下载
          </Button>
        )}
      </div>
      <ProgressBar value={verifying ? 100 : pct} height="h-1.5" label="下载新版管家" />
    </div>
  );
}

function RestartNotice({ s, busy, onRestart, onLater }: { s: AppUpdateStatus; busy: Op | null; onRestart: () => void; onLater?: () => void }) {
  const ver = s.pending_restart_version ? `v${s.pending_restart_version}` : null;
  const rollback = s.restart_reason === "rollback";
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-ctl bg-accent-soft px-3.5 py-3" data-testid="app-update-pending">
      <CircleCheck className="size-4 shrink-0 text-accent-ink" />
      <div className="min-w-[200px] flex-1">
        <p className="text-callout font-medium text-ink">{rollback ? `已换回上一版${ver ? `（${ver}）` : ""}，重启管家后生效` : "已替换，重启管家后生效"}</p>
        <p className="mt-0.5 text-footnote text-ink-2">{ver ? `重启后用的就是 ${ver}。` : "重启后就是新的版本。"}正在进行的事情会先保存好再重启。</p>
      </div>
      <div className="flex shrink-0 flex-wrap gap-2">
        {onLater && (
          <Button size="sm" variant="ghost" onClick={onLater}>
            稍后手动重启
          </Button>
        )}
        <Button size="sm" variant="primary" icon={<RotateCcw className="size-3.5" />} loading={busy === "restart"} onClick={onRestart} data-testid="app-update-restart">
          重启管家
        </Button>
      </div>
    </div>
  );
}

function GameRunningNote({ children }: { children: ReactNode }) {
  return (
    <p className="flex items-start gap-1.5 text-footnote text-warning" data-testid="app-update-game-running">
      <TriangleAlert className="mt-0.5 size-3.5 shrink-0" />
      <span className="min-w-0">{children}</span>
    </p>
  );
}

function NotWritableNote({ onOpenPage }: { onOpenPage: () => void }) {
  return (
    <div className="flex flex-wrap items-start gap-x-3 gap-y-2 rounded-ctl bg-warning-soft px-3.5 py-2.5" data-testid="app-update-readonly">
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="min-w-[200px] flex-1 text-footnote leading-relaxed text-ink-2">
        管家所在的文件夹不能写入（比如放在了 Program Files 里），所以没法自动换新版本。可以点「打开下载页」手动下载覆盖，或者把管家文件夹挪到普通位置（比如 D 盘下的一个文件夹）。
      </p>
      <Button size="sm" variant="secondary" icon={<ExternalLink className="size-3.5" />} onClick={onOpenPage}>
        打开下载页
      </Button>
    </div>
  );
}

/* ══════════════════════════ 更新说明弹窗 ══════════════════════════ */

function AppUpdateDialog() {
  const a = useUpdateActions();
  const { st, running } = a;
  const s = st.status;
  const close = () => patch({ open: false });
  if (!st.open || !s) return null;
  const latest = s.latest;
  const ready = !!latest && s.downloaded_version === latest.version;
  const downloading = st.busy === "download" || s.downloading;
  const pending = s.pending_restart;
  const err = st.error && st.error.op !== "check" && st.error.op !== "rollback" ? st.error : null;
  const canUpdate = s.has_update && !!latest;

  let footer: ReactNode;
  if (pending) footer = null;
  else if (downloading)
    footer = (
      <Button variant="ghost" onClick={close}>
        以后再说
      </Button>
    );
  else if (ready)
    footer = (
      <>
        <Button variant="ghost" onClick={close}>
          以后再说
        </Button>
        <Button variant="primary" icon={<RotateCcw className="size-4" />} loading={st.busy === "apply" || st.busy === "restart"} disabled={running} onClick={a.applyAndRestart} data-testid="app-update-apply">
          替换并重启
        </Button>
      </>
    );
  else if (canUpdate)
    footer = (
      <>
        {!s.is_skipped && (
          <Button variant="ghost" className="mr-auto" loading={st.busy === "skip"} onClick={a.skip} data-testid="app-update-skip">
            跳过这个版本
          </Button>
        )}
        <Button variant="ghost" onClick={close}>
          以后再说
        </Button>
        {s.exe_dir_writable ? (
          <Button variant="primary" icon={<Download className="size-4" />} onClick={a.download} data-testid="app-update-download">
            立即更新
          </Button>
        ) : (
          <Button variant="primary" icon={<ExternalLink className="size-4" />} onClick={() => a.openPage()}>
            打开下载页
          </Button>
        )}
      </>
    );
  else
    footer = (
      <Button variant="primary" onClick={close}>
        知道了
      </Button>
    );

  return (
    <Modal
      open
      onClose={close}
      width="max-w-xl"
      icon={
        <ModalIcon>
          <CircleArrowUp className="size-4" />
        </ModalIcon>
      }
      title={pending ? "重启管家完成更新" : canUpdate ? "管家有新版本" : "管家已是最新版本"}
      footer={footer}
    >
      <div className="space-y-3" data-testid="app-update-dialog">
        {latest && canUpdate && (
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5 rounded-ctl bg-fill px-3.5 py-2.5">
            <span className="num flex items-center gap-1.5 text-callout font-medium text-ink" data-testid="app-update-versions">
              <span className="text-ink-3">v{s.current_version}</span>
              <ArrowRight className="size-3.5 text-ink-4" />
              <span className="text-accent-ink">v{latest.version}</span>
            </span>
            <span className="text-footnote text-ink-3">发布于 {formatBeijingDate(latest.published_at, "未知日期")}</span>
            <span className="text-footnote text-ink-3">安装包约 {formatBytes(latest.asset_size)}</span>
            {s.is_skipped && <span className="text-footnote text-ink-3">（你之前跳过了这一版的提醒）</span>}
          </div>
        )}

        {pending && <RestartNotice s={s} busy={st.busy} onRestart={a.restart} onLater={close} />}

        {err && (
          <ErrorBox
            err={err}
            onRetry={(k) => (k === "download" ? a.download() : a.check())}
            onOpenPage={(u) => a.openPage(u)}
            onClose={() => patch({ error: null })}
          />
        )}

        {!pending && downloading && st.progress && <DownloadProgress p={st.progress} onCancel={a.cancel} />}
        {!pending && downloading && !st.progress && (
          <p className="flex items-center gap-1.5 text-callout text-ink-2">
            <LoaderCircle className="size-4 animate-spin text-accent-ink" /> 正在下载新版…
          </p>
        )}

        {!pending && ready && !downloading && (
          <div className="space-y-1.5 rounded-ctl bg-success-soft px-3.5 py-2.5" data-testid="app-update-ready">
            <p className="flex items-center gap-1.5 text-callout font-medium text-success">
              <ShieldCheck className="size-4 shrink-0" />
              新版已经下载好，并通过了安全校验
            </p>
            <p className="text-footnote text-ink-2">点「替换并重启」就能用上新版。替换前会自动备份当前的程序和数据，不满意可以在「设置」里回到上一版。</p>
            {running && <GameRunningNote>星露谷正在运行，先退出游戏再替换。退出后按钮会自动亮起。</GameRunningNote>}
          </div>
        )}

        {!pending && canUpdate && !s.exe_dir_writable && <NotWritableNote onOpenPage={() => a.openPage()} />}

        {latest && canUpdate && (
          <div>
            <p className="mb-1.5 text-footnote font-medium text-ink-3">这次更新了什么</p>
            <div className="scroll-thin max-h-[38vh] overflow-y-auto rounded-ctl bg-fill px-3.5 py-2.5">
              {latest.body.trim() ? <ReleaseNotes text={latest.body} /> : <p className="text-footnote text-ink-3">这一版没有写更新说明。</p>}
            </div>
            <details className="mt-2 text-caption text-ink-3">
              <summary className="cursor-pointer select-none">安全校验码和发布页</summary>
              <p className="num mt-1 break-all select-text">安全校验码（SHA-256）：{latest.sha256 || "无"}</p>
              <Button size="xs" variant="link" className="mt-1" icon={<ExternalLink className="size-3" />} onClick={() => a.openPage(latest.html_url)}>
                在 GitHub 查看完整发布页
              </Button>
            </details>
          </div>
        )}

        {!canUpdate && !pending && <p className="text-callout text-ink-2">当前用的 v{s.current_version} 已经是最新版本。</p>}
      </div>
    </Modal>
  );
}

/* ══════════════════════════ 底部状态条胶囊 ══════════════════════════ */

export function AppUpdatePill() {
  const st = useAppUpdate();
  const s = st.status;
  if (!s) return null;
  if (s.pending_restart) {
    return (
      <button type="button" data-testid="app-update-pill" onClick={openAppUpdateDialog} className="flex h-6 shrink-0 items-center gap-1 rounded-full bg-accent-soft px-2.5 font-medium text-accent-ink hover:brightness-[0.97]">
        <RotateCcw className="size-3.5" />
        重启管家后生效
      </button>
    );
  }
  if (!s.should_prompt || !s.latest) return null;
  const downloading = st.busy === "download" || s.downloading;
  const ready = s.downloaded_version === s.latest.version;
  const pct = st.progress ? Math.round(st.progress.percent) : null;
  const label = downloading ? (pct != null ? `正在下载新版 ${pct}%` : "正在下载新版…") : ready ? "新版已下载，可以替换" : `有新版本 v${s.latest.version}`;
  return (
    <button
      type="button"
      data-testid="app-update-pill"
      title="点开看看这次更新了什么"
      onClick={openAppUpdateDialog}
      className="flex h-6 shrink-0 items-center gap-1 rounded-full bg-accent-soft px-2.5 font-medium text-accent-ink hover:brightness-[0.97]"
    >
      {downloading ? <LoaderCircle className="size-3.5 animate-spin" /> : <CircleArrowUp className="size-3.5" />}
      <span className="num">{label}</span>
    </button>
  );
}

/* ══════════════════════════ 设置页卡片 ══════════════════════════ */

export function AppUpdateCard() {
  const a = useUpdateActions();
  const { st, running } = a;
  const { settings, setSettings } = useApp();
  const toast = useToast();
  const s = st.status;
  const [savingToggle, setSavingToggle] = useState(false);

  useEffect(() => {
    void refreshAppUpdateStatus();
  }, []);

  const toggleAuto = async (on: boolean) => {
    setSavingToggle(true);
    try {
      const r = await api.updateSettings({ auto_check_app_update: on });
      setSettings(r);
      toast.success(on ? "已打开：启动时自动检查管家更新" : "已关闭：启动时不再自动检查", on ? undefined : "需要时点「检查管家更新」手动查就行。");
    } catch (e) {
      toast.error("保存开关没成功", e);
    } finally {
      setSavingToggle(false);
    }
  };

  const err = st.error && (st.error.op === "check" || st.error.op === "rollback" || !st.open) ? st.error : null;
  const latest = s?.latest ?? null;
  const downloading = st.busy === "download" || !!s?.downloading;
  const ready = !!latest && s?.downloaded_version === latest.version;

  let line: ReactNode = null;
  if (s && !s.pending_restart) {
    if (s.has_update && latest) {
      line = (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-ctl bg-accent-soft px-3.5 py-2.5" data-testid="app-update-found">
          <CircleArrowUp className="size-4 shrink-0 text-accent-ink" />
          <p className="min-w-[180px] flex-1 text-callout text-ink">
            {downloading ? `正在下载新版 v${latest.version}${st.progress ? ` ${Math.round(st.progress.percent)}%` : "…"}` : ready ? `新版 v${latest.version} 已下载好，可以替换` : `发现新版本 v${latest.version}`}
            {s.is_skipped && !downloading && !ready && <span className="text-ink-3">（你之前跳过了提醒）</span>}
          </p>
          <Button size="sm" variant="primary" onClick={openAppUpdateDialog} data-testid="app-update-open">
            {downloading ? "查看下载进度" : ready ? "去替换" : "查看更新说明"}
          </Button>
        </div>
      );
    } else if (s.last_checked_at) {
      line = (
        <p className="flex items-center gap-1.5 text-callout text-success" data-testid="app-update-latest">
          <CircleCheck className="size-4 shrink-0" />
          当前已是最新版本
        </p>
      );
    }
  }

  return (
    <div className="space-y-4" data-testid="app-update-card">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
        <div className="min-w-[220px] flex-1">
          <p className="text-callout font-medium text-ink">
            模组管家 <span className="num">v{s?.current_version ?? "…"}</span>
          </p>
          <p className="mt-0.5 text-footnote text-ink-3" data-testid="app-update-last-checked">
            上次检查：{s?.last_checked_at ? `${formatBeijing(s.last_checked_at)}（北京时间）` : "尚未检查"}
          </p>
        </div>
        <div className="flex shrink-0 flex-wrap gap-2">
          <Button size="sm" variant="ghost" icon={<ExternalLink className="size-3.5" />} onClick={() => a.openPage()}>
            打开下载页
          </Button>
          <Button size="sm" variant="secondary" icon={<RefreshCw className="size-3.5" />} loading={st.busy === "check"} disabled={!!st.busy && st.busy !== "check"} onClick={a.check} data-testid="app-update-check">
            检查管家更新
          </Button>
        </div>
      </div>

      {s?.pending_restart && <RestartNotice s={s} busy={st.busy} onRestart={a.restart} />}
      {line}
      {err && (
        <ErrorBox
          err={err}
          onRetry={(k) => (k === "download" ? a.download() : a.check())}
          onOpenPage={(u) => a.openPage(u)}
          onClose={() => patch({ error: null })}
        />
      )}
      {s && !s.exe_dir_writable && <NotWritableNote onOpenPage={() => a.openPage()} />}

      <div className="flex items-center gap-3 rounded-ctl bg-fill px-3.5 py-2.5">
        <div className="min-w-0 flex-1">
          <p className="text-callout text-ink">启动时自动检查管家更新</p>
          <p className="text-caption leading-relaxed text-ink-3">打开管家几秒后悄悄查一次；有新版只在底部状态条提醒，不会弹窗打断你。关掉后不再自动联网检查，上面的按钮照样能手动查。</p>
        </div>
        <Switch checked={settings?.auto_check_app_update ?? true} onChange={toggleAuto} loading={savingToggle} label="启动时自动检查管家更新" />
      </div>

      {s?.can_rollback && !(s.pending_restart && s.restart_reason === "rollback") && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-t border-sep pt-3.5" data-testid="app-rollback">
          <div className="min-w-[200px] flex-1">
            <p className="text-footnote text-ink-2">新版用着不顺手？可以回到升级前的版本。</p>
            {running && <GameRunningNote>请先退出星露谷再回退管家版本。</GameRunningNote>}
          </div>
          <Button size="sm" variant="secondary" icon={<History className="size-3.5" />} disabled={running || (!!st.busy && st.busy !== "rollback")} loading={st.busy === "rollback"} onClick={a.rollback} data-testid="app-rollback-btn">
            回到上一版{s.rollback_version ? `（v${s.rollback_version}）` : ""}
          </Button>
        </div>
      )}
      {ready && running && !s?.pending_restart && <GameRunningNote>新版已下载好；星露谷正在运行，等退出游戏后再替换。</GameRunningNote>}
    </div>
  );
}

