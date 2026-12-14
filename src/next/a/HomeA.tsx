// 方向 A · 首页：能不能玩 + 待办清单 + 开始游戏
import type { ReactNode } from "react";
import { ArrowRight, Check, CircleAlert, CloudDownload, PackageOpen, Play, Sparkles, Wrench } from "lucide-react";
import { useApp } from "../../lib/app-context";
import { cx, formatBytes, formatNumber, formatRelative } from "../../lib/format";
import { useAppearance } from "../theme";
import { greeting, NBtn, Skeleton } from "../kit";
import { useHomeModel, useLaunch, type Todo } from "../model";
import { Landscape } from "./Landscape";

const KIND: Record<Todo["kind"], { icon: ReactNode; ribbon: string; chip: string; label: string }> = {
  fix: { icon: <Wrench className="size-4" />, ribbon: "bg-n-danger", chip: "bg-n-danger-soft text-n-danger-ink", label: "需要修" },
  update: { icon: <CloudDownload className="size-4" />, ribbon: "bg-n-info", chip: "bg-n-info-soft text-n-info-ink", label: "可更新" },
  install: { icon: <PackageOpen className="size-4" />, ribbon: "bg-n-warn", chip: "bg-n-warn-soft text-n-warn-ink", label: "待安装" },
  tip: { icon: <Sparkles className="size-4" />, ribbon: "bg-n-special", chip: "bg-n-special-soft text-n-special", label: "可选" },
};

export function HomeA() {
  const { navigate } = useApp();
  const m = useHomeModel();
  const L = useLaunch();
  const ap = useAppearance();
  const o = m.o;
  const c = o?.counts;
  const running = L.gameRunning || L.launch.phase === "starting";

  const headline =
    m.status === "loading"
      ? "正在看看你的农场…"
      : running
        ? L.launch.phase === "ready"
          ? "游戏进行中，玩得开心！"
          : "正在进入星露谷…"
        : m.status === "blocked"
          ? "暂时还开不了游戏"
          : m.status === "attention"
            ? `可以开玩，不过有 ${m.fixCount} 件事建议先处理`
            : "一切就绪，可以开玩啦";

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto px-6 pb-8">
      {/* Hero */}
      <section className="relative overflow-hidden rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface shadow-[var(--n-shadow-2)]">
        <Landscape season={ap.resolvedSeason} dark={ap.resolvedMode === "dark"} className="absolute inset-y-0 right-0 h-full w-[62%] max-w-[760px]" />
        <div className="absolute inset-y-0 right-0 w-[62%] max-w-[760px] bg-gradient-to-r from-n-surface via-n-surface/40 to-transparent" />
        <div className="relative flex min-h-[260px] flex-col justify-center gap-4 px-8 py-8 xl:min-h-[300px] xl:px-10">
          <p className="text-[14px] font-medium text-n-season-ink">{greeting()}，农场主</p>
          <h1 className="max-w-[560px] text-[30px] leading-[1.25] font-bold tracking-tight xl:text-[34px]">{headline}</h1>
          {o && c ? (
            <p className="max-w-[520px] text-[14.5px] text-n-text-2">
              这次会加载 <b className="num text-n-text">{formatNumber(c.enabled_suites + c.partial_suites)}</b> 个模组
              {m.active ? (
                <>
                  ，方案「<b className="text-n-text">{m.active.name}</b>」
                </>
              ) : null}
              {m.blockers && m.blockers.length > 0 ? `。原因：${m.blockers.join("、")}` : "。"}
            </p>
          ) : (
            <Skeleton className="h-5 w-80" />
          )}
          <div className="mt-1 flex flex-wrap items-center gap-3">
            {running ? (
              <div className="flex h-14 min-w-[260px] items-center gap-3 rounded-[var(--n-radius)] bg-n-accent-soft px-5">
                <span className="size-2.5 animate-pulse rounded-full bg-n-accent" />
                <div className="min-w-0 flex-1">
                  <p className="text-[14px] font-semibold text-n-accent">{L.launch.phase === "ready" ? "游戏已就绪" : `正在加载模组 ${L.pct}%`}</p>
                  <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-n-accent-line">
                    <div className="h-full rounded-full bg-n-accent transition-[width] duration-500" style={{ width: `${L.launch.phase === "ready" ? 100 : L.pct}%` }} />
                  </div>
                </div>
              </div>
            ) : (
              <NBtn variant="primary" size="xl" icon={<Play className="size-5 fill-current" />} loading={L.launching} disabled={m.status === "blocked"} onClick={L.start} className="min-w-[200px]">
                开始游戏
              </NBtn>
            )}
            <label className="flex cursor-pointer items-center gap-2 rounded-full bg-n-bg/80 px-3.5 py-2 text-[13px] text-n-text-2 backdrop-blur">
              <input type="checkbox" className="size-4 accent-[var(--n-accent)]" checked={L.backupOn} onChange={(e) => L.setBackupPref(e.target.checked)} />
              开玩前自动备份存档
            </label>
          </div>
        </div>
      </section>

      <div className="mt-6 grid gap-6 xl:grid-cols-[minmax(0,1fr)_340px]">
        {/* 待办 */}
        <section aria-labelledby="todo-h">
          <div className="mb-3 flex items-baseline gap-2">
            <h2 id="todo-h" className="text-[18px] font-bold">
              待办清单
            </h2>
            <span className="text-[13px] text-n-text-3">{m.todos.length ? `${m.todos.length} 件事 · 从上往下处理最省心` : ""}</span>
          </div>
          {m.status === "loading" ? (
            <div className="grid gap-3 lg:grid-cols-2">
              {[0, 1, 2, 3].map((i) => (
                <Skeleton key={i} className="h-[112px] rounded-[var(--n-radius)]" />
              ))}
            </div>
          ) : m.todos.length === 0 ? (
            <div className="flex items-center gap-4 rounded-[var(--n-radius)] border border-dashed border-n-accent-line bg-n-accent-soft px-6 py-8">
              <span className="flex size-12 items-center justify-center rounded-full bg-n-accent text-n-on-accent">
                <Check className="size-6" />
              </span>
              <div>
                <p className="text-[16px] font-semibold">今天没有要处理的事</p>
                <p className="text-[13.5px] text-n-text-2">所有模组都正常，安心种田吧。</p>
              </div>
            </div>
          ) : (
            <ul className="grid gap-3 lg:grid-cols-2">
              {m.todos.map((t) => {
                const k = KIND[t.kind];
                return (
                  <li key={t.id} className="relative flex overflow-hidden rounded-[var(--n-radius)] border border-n-line bg-n-surface shadow-[var(--n-shadow-1)]">
                    <span className={cx("w-1.5 shrink-0", k.ribbon)} aria-hidden />
                    <div className="flex min-w-0 flex-1 flex-col gap-2 p-4">
                      <div className="flex items-center gap-2">
                        <span className={cx("inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11.5px] font-semibold", k.chip)}>
                          {k.icon}
                          {k.label}
                        </span>
                      </div>
                      <p className="text-[15px] leading-snug font-semibold">{t.title}</p>
                      <p className="line-clamp-2 text-[13px] text-n-text-2">{t.detail}</p>
                      <div className="mt-auto pt-1">
                        <NBtn
                          size="sm"
                          variant={t.kind === "fix" ? "primary" : "secondary"}
                          iconRight={<ArrowRight className="size-3.5" />}
                          onClick={() => navigate(t.go[0], t.go[1])}
                        >
                          {t.action}
                        </NBtn>
                      </div>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </section>

        {/* 农场概况 */}
        <aside className="space-y-4">
          <section className="rounded-[var(--n-radius)] border border-n-line bg-n-surface p-5 shadow-[var(--n-shadow-1)]">
            <h2 className="mb-3 text-[15px] font-bold">我的农场</h2>
            {c && o ? (
              <dl className="grid grid-cols-2 gap-3">
                <Stat label="模组总数" value={formatNumber(c.total_suites)} onClick={() => navigate("library", { bucket: "all" })} />
                <Stat label="已启用" value={formatNumber(c.enabled_suites)} tone="accent" onClick={() => navigate("library", { bucket: "enabled" })} />
                <Stat label="已停用" value={formatNumber(c.disabled_suites)} onClick={() => navigate("library", { bucket: "disabled" })} />
                <Stat label="占用空间" value={formatBytes(o.categories.reduce((n, x) => n + x.disk_bytes, 0))} />
              </dl>
            ) : (
              <Skeleton className="h-28" />
            )}
            {o && (
              <p className="mt-4 text-[12.5px] text-n-text-3">
                游戏 {o.game_version ?? "未找到"} · SMAPI {o.smapi_installed_version ?? "未安装"}
                {o.smapi_update_available && <span className="text-n-warn-ink">（可升级）</span>} · 上次检查更新 {formatRelative(o.last_check_at)}
              </p>
            )}
          </section>
          <section className="rounded-[var(--n-radius)] border border-n-line bg-n-surface p-5 shadow-[var(--n-shadow-1)]">
            <div className="flex items-center justify-between">
              <h2 className="text-[15px] font-bold">当前玩法方案</h2>
              <button type="button" onClick={() => navigate("profiles")} className="text-[13px] font-medium text-n-accent hover:underline">
                换一套
              </button>
            </div>
            {m.active ? (
              <div className="mt-3 flex items-center gap-3">
                <span className="h-10 w-1.5 rounded-full" style={{ background: m.active.color }} />
                <div className="min-w-0">
                  <p className="truncate text-[14.5px] font-semibold">{m.active.name}</p>
                  <p className="text-[12.5px] text-n-text-3">
                    {formatNumber(m.active.enabled_count)} 个启用 · {m.active.bound_save_folder ? `绑定存档 ${m.active.bound_save_folder.split("_")[0]}` : "未绑定存档"}
                  </p>
                </div>
              </div>
            ) : (
              <p className="mt-2 text-[13px] text-n-text-3">还没有方案。方案能让不同存档用不同的模组组合。</p>
            )}
          </section>
          {c && c.missing_deps_count + c.smapi_error_count === 0 && (
            <p className="flex items-center gap-2 px-1 text-[13px] text-n-text-3">
              <CircleAlert className="size-4" /> 上次游戏没有报错
            </p>
          )}
        </aside>
      </div>
    </div>
  );
}

function Stat({ label, value, tone, onClick }: { label: string; value: ReactNode; tone?: "accent"; onClick?: () => void }) {
  const Comp = onClick ? "button" : "div";
  return (
    <Comp
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={cx("rounded-[12px] bg-n-bg px-3 py-2.5 text-left", onClick && "transition-colors hover:bg-n-sunk")}
    >
      <dt className="text-[12px] text-n-text-3">{label}</dt>
      <dd className={cx("num mt-0.5 text-[20px] font-bold", tone === "accent" ? "text-n-accent" : "text-n-text")}>{value}</dd>
    </Comp>
  );
}
