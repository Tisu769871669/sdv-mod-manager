// 底部状态条：后台任务进度（扫描 / 下载 / 安装 / 翻译 / 切方案…）+ 游戏状态 + 北京时间
import { CircleCheck, Gamepad2, LoaderCircle } from "lucide-react";
import { useApp } from "../lib/app-context";
import { useNow } from "../lib/hooks";
import { cx, formatBeijingClock, formatMs, formatNumber } from "../lib/format";
import { AppUpdatePill } from "../components/AppUpdate";

export function StatusStrip() {
  const { tasks, lastEvent, overview, lastScanMs, gameRunning, launch, isNative } = useApp();
  const now = useNow(1000);
  const shown = tasks.slice(-3);
  const running = tasks.filter((t) => !t.done);
  return (
    <footer className="flex h-8 shrink-0 items-center gap-3 px-6 text-caption text-ink-3 shadow-hairline-top" aria-live="polite">
      <div className="flex min-w-0 flex-1 items-center gap-2">
        {shown.length === 0 ? (
          <span className="flex min-w-0 items-center gap-1.5">
            <CircleCheck className="size-3.5 shrink-0 text-success" />
            <span className="shrink-0">一切就绪</span>
            {lastEvent && <span className="truncate text-ink-3">· 最近：{lastEvent.message}（{formatBeijingClock(lastEvent.timestamp)}）</span>}
          </span>
        ) : (
          shown.map((t) => {
            const pct = t.total > 0 ? Math.min(100, Math.round((t.current / t.total) * 100)) : null;
            return (
              <span
                key={t.key}
                data-task={t.type}
                className={cx("flex h-6 min-w-0 animate-fade-in items-center gap-1.5 rounded-full px-2.5", t.done ? "text-success" : "bg-fill-2 text-ink-2")}
                title={t.message}
              >
                {t.done ? <CircleCheck className="size-3.5 shrink-0" /> : <LoaderCircle className="size-3.5 shrink-0 animate-spin text-accent-ink" />}
                <b className="shrink-0 font-medium">{t.label}</b>
                <span className="max-w-[240px] truncate" title={t.message}>{t.message}</span>
                {pct != null && !t.done && (
                  <>
                    <span className="h-1 w-16 shrink-0 overflow-hidden rounded-full bg-fill-3" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} aria-label={t.label}>
                      <span className="block h-full rounded-full bg-accent transition-[width] duration-300" style={{ width: `${pct}%` }} />
                    </span>
                    <span className="num shrink-0">{pct}%</span>
                  </>
                )}
              </span>
            );
          })
        )}
        {running.length > 3 && <span className="num">+{running.length - 3}</span>}
      </div>
      <div className="flex shrink-0 items-center gap-4">
        <AppUpdatePill />
        {gameRunning && (
          <span className="flex items-center gap-1 font-medium text-accent-ink" data-testid="status-game">
            <Gamepad2 className="size-3.5" />
            {/* 只有从管家点开始游戏、还没到标题画面时才算「加载中」；从 Steam 直接启动的（phase 停在 idle / exited）按「进行中」显示 */}
            {launch.phase === "starting" || launch.phase === "loading"
              ? "游戏加载中"
              : launch.phase === "timeout"
                ? "游戏还没到标题画面（已停止计时）"
                : "游戏进行中（这时不能改模组）"}
          </span>
        )}
        {overview && (
          <span className="hidden lg:inline" title={`${formatNumber(overview.counts.total_manifests)} 个组件文件夹 · ${overview.mods_dir}`}>
            {formatNumber(overview.counts.total_suites)} 个模组 · 扫描用时 {formatMs(lastScanMs ?? overview.last_scan_ms)}
          </span>
        )}
        {!isNative && <span className="text-ink-4">开发预览数据</span>}
        <span className="num" title="北京时间">
          北京 {formatBeijingClock(now)}
        </span>
      </div>
    </footer>
  );
}
