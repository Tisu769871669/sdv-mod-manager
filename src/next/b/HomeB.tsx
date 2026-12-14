// 方向 B · 首页：封面拼贴英雄区 + 大号状态 + 开始游戏 + 需要处理 + 可更新货架
import { useMemo } from "react";
import { ArrowRight, ArrowUpRight, Check, Play } from "lucide-react";
import { useApp } from "../../lib/app-context";
import { cx, formatBytes, formatNumber } from "../../lib/format";
import { ModAvatar } from "../../components/ModAvatar";
import { NBtn, Skeleton } from "../kit";
import { hasUpdate, prettyCategory, useAllSuites, useHomeModel, useLaunch } from "../model";

export function HomeB() {
  const { navigate, openSuite } = useApp();
  const m = useHomeModel();
  const L = useLaunch();
  const list = useAllSuites();
  const all = list.data?.items ?? [];
  const covers = useMemo(() => all.filter((s) => s.thumbnail_url && s.enabled_state !== "disabled").slice(0, 24), [all]);
  const updatable = useMemo(() => all.filter(hasUpdate).slice(0, 12), [all]);
  const c = m.o?.counts;
  const running = L.gameRunning || L.launch.phase === "starting";
  const statusDot = m.status === "ready" ? "bg-n-accent" : m.status === "attention" ? "bg-n-warn" : m.status === "blocked" ? "bg-n-danger" : "bg-n-text-4";
  const statusWord =
    running ? (L.launch.phase === "ready" ? "游戏进行中" : "正在启动") : m.status === "ready" ? "准备就绪" : m.status === "attention" ? `可以开玩 · 建议先处理 ${m.fixCount} 件事` : m.status === "blocked" ? "暂时开不了" : "检查中";

  return (
    <div className="scroll-thin min-h-0 flex-1 overflow-y-auto">
      {/* Hero：封面拼贴 */}
      <section className="relative isolate overflow-hidden">
        <div className="absolute inset-0 -z-10 grid grid-cols-8 gap-1 opacity-60 blur-[2px] saturate-[1.1] max-[1280px]:grid-cols-6" aria-hidden>
          {covers.map((s) => (
            <div key={s.suite_key} className="aspect-[4/3] overflow-hidden">
              <ModAvatar suite={s} cover />
            </div>
          ))}
        </div>
        <div className="absolute inset-0 -z-10 bg-[linear-gradient(90deg,var(--n-bg)_0%,color-mix(in_srgb,var(--n-bg)_88%,transparent)_45%,color-mix(in_srgb,var(--n-bg)_40%,transparent)_100%)]" />
        <div className="absolute inset-x-0 bottom-0 -z-10 h-32 bg-gradient-to-t from-n-bg to-transparent" />
        <div className="mx-auto flex max-w-[1480px] flex-col gap-5 px-10 pt-14 pb-12 max-[1280px]:px-8">
          <p className="flex items-center gap-2 text-[13px] font-semibold tracking-wide text-n-text-2">
            <span className={cx("size-2 rounded-full", statusDot, running && "animate-pulse")} />
            {statusWord}
          </p>
          <h1 className="max-w-[720px] text-[44px] leading-[1.08] font-bold tracking-[-0.02em] max-[1280px]:text-[38px]">
            {c ? (
              <>
                <span className="num">{formatNumber(c.enabled_suites + c.partial_suites)}</span> 个模组，
                <br />
                {m.status === "blocked" ? "还差一步就能开玩。" : "随时可以出发。"}
              </>
            ) : (
              <Skeleton className="h-24 w-[520px]" />
            )}
          </h1>
          <p className="max-w-[560px] text-[15px] text-n-text-2">
            {m.active ? `方案「${m.active.name}」` : "未选择方案"}
            {m.blockers?.length ? ` · ${m.blockers.join("、")}` : ""} · {L.backupOn ? "开玩前自动备份存档" : "不自动备份存档"}
          </p>
          <div className="flex flex-wrap items-center gap-3 pt-1">
            {running ? (
              <div className="flex h-14 min-w-[280px] items-center gap-3 rounded-full border border-n-accent-line bg-n-accent-soft px-6">
                <span className="size-2.5 animate-pulse rounded-full bg-n-accent" />
                <span className="text-[15px] font-semibold text-n-accent">{L.launch.phase === "ready" ? "游戏已就绪" : `正在加载模组 ${L.pct}%`}</span>
              </div>
            ) : (
              <button
                type="button"
                onClick={L.start}
                disabled={L.launching || m.status === "blocked"}
                className="group flex h-14 items-center gap-3 rounded-full bg-n-accent pr-7 pl-6 text-[17px] font-bold text-n-on-accent shadow-[0_10px_40px_-8px_color-mix(in_srgb,var(--n-accent)_65%,transparent)] transition-transform hover:-translate-y-0.5 hover:bg-n-accent-hover disabled:opacity-60"
              >
                <span className="grid size-8 place-items-center rounded-full bg-black/15">
                  <Play className="size-4 fill-current" />
                </span>
                开始游戏
              </button>
            )}
            <NBtn variant="secondary" size="lg" className="!rounded-full" onClick={() => L.setBackupPref(!L.backupOn)} aria-pressed={L.backupOn}>
              {L.backupOn ? <Check className="size-4 text-n-accent" /> : <span className="size-4 rounded border border-n-line-strong" />}
              自动备份存档
            </NBtn>
            <NBtn variant="ghost" size="lg" className="!rounded-full" onClick={() => navigate("profiles")}>
              切换方案
            </NBtn>
          </div>
        </div>
      </section>

      <div className="mx-auto grid max-w-[1480px] gap-6 px-10 pb-12 max-[1280px]:px-8 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        {/* 需要处理 */}
        <section className="rounded-[var(--n-radius-lg)] border border-n-line bg-n-surface">
          <header className="flex items-baseline justify-between px-6 pt-5 pb-3">
            <h2 className="text-[17px] font-semibold">需要处理</h2>
            <span className="text-[13px] text-n-text-3">{m.todos.length} 项</span>
          </header>
          {m.status === "loading" ? (
            <div className="space-y-2 px-6 pb-6">
              {[0, 1, 2].map((i) => (
                <Skeleton key={i} className="h-14" />
              ))}
            </div>
          ) : m.todos.length === 0 ? (
            <p className="px-6 pb-8 text-[14px] text-n-text-2">一切正常，没有要处理的事。</p>
          ) : (
            <ul className="divide-y divide-n-line border-t border-n-line">
              {m.todos.map((t) => (
                <li key={t.id}>
                  <button type="button" onClick={() => navigate(t.go[0], t.go[1])} className="group flex w-full items-center gap-5 px-6 py-4 text-left transition-colors hover:bg-n-raised">
                    <span
                      className={cx(
                        "num w-12 shrink-0 text-right text-[28px] leading-none font-bold tracking-tight",
                        t.kind === "fix" ? "text-n-danger" : t.kind === "update" ? "text-n-info" : t.kind === "install" ? "text-n-warn" : "text-n-text-3",
                      )}
                    >
                      {t.count}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[14.5px] font-semibold">{t.title.replace(/^\d+\s*/, "")}</span>
                      <span className="block truncate text-[13px] text-n-text-3">{t.detail}</span>
                    </span>
                    <span className="flex shrink-0 items-center gap-1 text-[13px] font-semibold text-n-accent opacity-80 group-hover:opacity-100">
                      {t.action}
                      <ArrowRight className="size-3.5 transition-transform group-hover:translate-x-0.5" />
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        {/* 可更新货架 */}
        <section className="min-w-0">
          <header className="flex items-baseline justify-between pb-3">
            <h2 className="text-[17px] font-semibold">有新版本</h2>
            <button type="button" onClick={() => navigate("updates", { tab: "queue" })} className="flex items-center gap-1 text-[13px] font-medium text-n-text-3 hover:text-n-text">
              全部更新 <ArrowUpRight className="size-3.5" />
            </button>
          </header>
          <div className="grid grid-cols-3 gap-3 max-[1500px]:grid-cols-2">
            {(list.data ? updatable.slice(0, 6) : Array.from({ length: 6 }, () => null)).map((s, i) =>
              s ? (
                <button
                  key={s.suite_key}
                  type="button"
                  onClick={() => openSuite(s.suite_key)}
                  className="group overflow-hidden rounded-[var(--n-radius)] border border-n-line bg-n-surface text-left transition-[border-color,transform] hover:-translate-y-0.5 hover:border-n-line-strong"
                >
                  <div className="aspect-[16/9] overflow-hidden bg-n-sunk">
                    <ModAvatar suite={s} cover className="transition-transform duration-500 group-hover:scale-[1.04]" />
                  </div>
                  <div className="p-3">
                    <p className="truncate text-[13.5px] font-semibold">{s.display_name}</p>
                    <p className="num mt-0.5 truncate text-[12px] text-n-text-3">
                      {s.installed_version} → <span className="font-semibold text-n-info">{s.latest_version ?? "新汉化"}</span>
                    </p>
                  </div>
                </button>
              ) : (
                <Skeleton key={i} className="aspect-[4/3] rounded-[var(--n-radius)]" />
              ),
            )}
          </div>
        </section>
      </div>

      {m.o && (
        <section className="mx-auto max-w-[1480px] px-10 pb-14 max-[1280px]:px-8">
          <h2 className="pb-3 text-[17px] font-semibold">按分类浏览</h2>
          <div className="grid grid-cols-4 gap-3 max-[1280px]:grid-cols-3">
            {m.o.categories
              .filter((x) => x.total > 0)
              .map((cat) => (
                <button
                  key={cat.name}
                  type="button"
                  onClick={() => navigate("library", { category: cat.name })}
                  className="flex items-center justify-between rounded-[var(--n-radius)] border border-n-line bg-n-surface px-4 py-3.5 text-left transition-colors hover:border-n-line-strong hover:bg-n-raised"
                >
                  <span className="min-w-0">
                    <span className="block truncate text-[14px] font-semibold">{prettyCategory(cat.name)}</span>
                    <span className="num block text-[12px] text-n-text-3">
                      {cat.total} 个 · {formatBytes(cat.disk_bytes)}
                    </span>
                  </span>
                  {cat.issues > 0 && <span className="num rounded-full bg-n-danger-soft px-2 text-[11.5px] leading-5 font-semibold text-n-danger-ink">{cat.issues}</span>}
                </button>
              ))}
          </div>
        </section>
      )}
    </div>
  );
}
