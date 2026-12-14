import { Activity, CircleCheck, Cpu, HardDrive, LoaderCircle } from "lucide-react";
import { useApp } from "../lib/app-context";
import { useNow } from "../lib/hooks";
import { cx, formatBeijing, formatBeijingClock, formatMs, formatNumber } from "../lib/format";

/** 底部非阻塞状态栏：实时进度胶囊（扫描/发现/下载/安装/切预设/nxm/SMAPI 启动）+ 北京时间时钟。 */
export function StatusBar() {
  const { tasks, lastEvent, overview, lastScanMs, gameRunning, launch, isNative } = useApp();
  const now = useNow(1000);
  const running = tasks.filter((t) => !t.done);
  const shown = tasks.slice(-3);

  return (
    <footer className="relative z-40 flex h-7 shrink-0 items-center gap-3 border-t border-line bg-linen/70 px-3 text-[11.5px] text-ink-mute">
      <div className="flex min-w-0 flex-1 items-center gap-2">
        {shown.length === 0 ? (
          <span className="flex items-center gap-1.5">
            <CircleCheck className="size-3.5 text-pine" />
            就绪
            {lastEvent && <span className="truncate text-ink-faint">· 最近：{lastEvent.message}（{formatBeijingClock(lastEvent.timestamp)}）</span>}
          </span>
        ) : (
          shown.map((t) => {
            const pct = t.total > 0 ? Math.min(100, Math.round((t.current / t.total) * 100)) : null;
            return (
              <span
                key={t.key}
                className={cx(
                  "flex h-5 min-w-0 animate-fade-in items-center gap-1.5 rounded-full border px-2",
                  t.done ? "border-pine-line bg-pine-soft text-pine" : "border-line bg-surface text-ink-soft",
                )}
                title={t.message}
              >
                {t.done ? <CircleCheck className="size-3 shrink-0" /> : <LoaderCircle className="size-3 shrink-0 animate-spin text-pine" />}
                <b className="shrink-0 font-semibold">{t.label}</b>
                <span className="max-w-[260px] truncate">{t.message}</span>
                {pct != null && !t.done && (
                  <>
                    <span className="h-1 w-14 shrink-0 overflow-hidden rounded-full bg-linen-deep">
                      <span className="block h-full rounded-full bg-pine transition-[width] duration-300" style={{ width: `${pct}%` }} />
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

      <div className="flex shrink-0 items-center gap-3">
        {gameRunning && (
          <span className="flex items-center gap-1 text-pine">
            <Activity className="size-3.5" />
            {launch.phase === "ready" ? "SMAPI 运行中" : "SMAPI 加载中"}
          </span>
        )}
        {overview && (
          <span className="hidden items-center gap-1 md:flex" title={overview.mods_dir}>
            <HardDrive className="size-3.5" />
            <span className="num">{formatNumber(overview.counts.total_manifests)}</span> manifest
          </span>
        )}
        <span className="hidden items-center gap-1 lg:flex" title={overview?.last_scan_at ? `上次扫描：${formatBeijing(overview.last_scan_at)}` : undefined}>
          <Cpu className="size-3.5" />
          Rust 内核 <span className="num">{formatMs(lastScanMs ?? overview?.last_scan_ms ?? null)}</span>
        </span>
        <span className={cx("rounded px-1.5 font-medium", isNative ? "bg-pine-soft text-pine" : "bg-amber-soft text-amber-ink")}>
          {isNative ? "Tauri 原生" : "预览 · Mock"}
        </span>
        <span className="num" title="北京时间（UTC+8）">
          北京 {formatBeijingClock(now)}
        </span>
      </div>
    </footer>
  );
}
