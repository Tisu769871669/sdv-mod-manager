// 底部状态条：后台任务进度（扫描 / 下载 / 安装 / 翻译 / 切方案…）+ 游戏状态 + 北京时间
import { CircleCheck, Gamepad2, LoaderCircle } from "lucide-react";
import { useApp } from "../lib/app-context";
import { useNow } from "../lib/hooks";
import { cx, formatBeijingClock, formatMs, formatNumber } from "../lib/format";

export function StatusStrip() {
  const { tasks, lastEvent, overview, lastScanMs, gameRunning, launch, isNative } = useApp();
  const now = useNow(1000);
  const shown = tasks.slice(-3);
  const running = tasks.filter((t) => !t.done);
  return (
    <footer className="flex h-8 shrink-0 items-center gap-3 border-t border-n-line bg-n-surface/70 px-5 text-[12px] text-n-text-3" aria-live="polite">
      <div className="flex min-w-0 flex-1 items-center gap-2">
        {shown.length === 0 ? (
          <span className="flex min-w-0 items-center gap-1.5">
            <CircleCheck className="size-3.5 shrink-0 text-n-accent" />
            <span className="shrink-0">一切就绪</span>
            {lastEvent && <span className="truncate text-n-text-4">· 最近：{lastEvent.message}（{formatBeijingClock(lastEvent.timestamp)}）</span>}
          </span>
        ) : (
          shown.map((t) => {
            const pct = t.total > 0 ? Math.min(100, Math.round((t.current / t.total) * 100)) : null;
            return (
              <span
                key={t.key}
                data-task={t.type}
                className={cx("flex h-6 min-w-0 animate-fade-in items-center gap-1.5 rounded-full border px-2.5", t.done ? "border-n-accent-line bg-n-accent-soft text-n-accent" : "border-n-line bg-n-surface text-n-text-2")}
                title={t.message}
              >
                {t.done ? <CircleCheck className="size-3.5 shrink-0" /> : <LoaderCircle className="size-3.5 shrink-0 animate-spin text-n-accent" />}
                <b className="shrink-0 font-semibold">{t.label}</b>
                <span className="max-w-[240px] truncate">{t.message}</span>
                {pct != null && !t.done && (
                  <>
                    <span className="h-1.5 w-16 shrink-0 overflow-hidden rounded-full bg-n-sunk" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} aria-label={t.label}>
                      <span className="block h-full rounded-full bg-n-accent transition-[width] duration-300" style={{ width: `${pct}%` }} />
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
        {gameRunning && (
          <span className="flex items-center gap-1 font-medium text-n-accent">
            <Gamepad2 className="size-3.5" />
            {launch.phase === "ready" ? "游戏进行中（这时不能改模组）" : "游戏加载中"}
          </span>
        )}
        {overview && (
          <span className="hidden lg:inline" title={`${formatNumber(overview.counts.total_manifests)} 个组件文件夹 · ${overview.mods_dir}`}>
            {formatNumber(overview.counts.total_suites)} 个模组 · 扫描用时 {formatMs(lastScanMs ?? overview.last_scan_ms)}
          </span>
        )}
        {!isNative && <span className="rounded-full bg-n-warn-soft px-2 font-medium text-n-warn-ink">开发预览数据</span>}
        <span className="num" title="北京时间">
          北京 {formatBeijingClock(now)}
        </span>
      </div>
    </footer>
  );
}
