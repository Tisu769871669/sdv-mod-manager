// 方向 A · 温暖田园 · 应用外壳
import { useEffect, type ReactNode } from "react";
import { Moon, Play, Search, SunMedium } from "lucide-react";
import { useApp, type ViewId } from "../../lib/app-context";
import { cx, formatNumber } from "../../lib/format";
import { setAppearance, useAppearance, type Season } from "../theme";
import { Kbd } from "../kit";
import { useLaunch } from "../model";
import { IcAid, IcBlossom, IcCan, IcCompass, IcGear, IcHome, IcHourglass, IcMaple, IcScroll, IcSeeds, IcSnow, IcSprout, IcSun, IcZh } from "./icons";

interface Item {
  id: ViewId;
  label: string;
  icon: ReactNode;
  badge?: number;
  tone?: "danger" | "info" | "neutral";
}

export function ShellA({ children }: { children: ReactNode }) {
  const { view, navigate, overview, profiles } = useApp();
  const ap = useAppearance();
  const c = overview?.counts;
  const fix = c ? c.missing_deps_count + c.smapi_error_count + c.duplicate_ids_count : 0;
  const main: Item[] = [
    { id: "overview", label: "首页", icon: <IcHome /> },
    { id: "library", label: "我的模组", icon: <IcSeeds />, badge: c?.total_suites, tone: "neutral" },
    { id: "search", label: "发现新模组", icon: <IcCompass /> },
    { id: "updates", label: "更新与安装", icon: <IcCan />, badge: c ? c.base_updatable + c.translation_only_update + c.staged_archives : undefined, tone: "info" },
    { id: "diagnostics", label: "问题修复", icon: <IcAid />, badge: fix || undefined, tone: "danger" },
  ];
  const more: Item[] = [
    { id: "profiles", label: "玩法方案", icon: <IcScroll />, badge: profiles.length || undefined, tone: "neutral" },
    { id: "workshop", label: "汉化中心", icon: <IcZh /> },
    { id: "history", label: "后悔药", icon: <IcHourglass />, badge: c?.trash_count || undefined, tone: "neutral" },
  ];

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        navigate("library", { search: "" });
        window.setTimeout(() => document.querySelector<HTMLInputElement>("[data-mod-search]")?.focus(), 60);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);

  const navBtn = (it: Item) => {
    const active = view === it.id;
    return (
      <button
        key={it.id}
        type="button"
        onClick={() => navigate(it.id)}
        aria-current={active ? "page" : undefined}
        className={cx(
          "group relative flex h-11 w-full items-center gap-3 rounded-[12px] px-3 text-left text-[14px] font-medium transition-colors",
          active ? "bg-n-season-soft text-n-text" : "text-n-text-2 hover:bg-n-sunk hover:text-n-text",
        )}
      >
        <span className={cx("shrink-0 transition-colors", active ? "text-n-season-ink" : "text-n-text-3 group-hover:text-n-text-2")}>{it.icon}</span>
        <span className="min-w-0 flex-1 truncate">{it.label}</span>
        {it.badge != null && it.badge > 0 && (
          <span
            className={cx(
              "num rounded-full px-2 text-[11.5px] leading-[20px] font-semibold",
              it.tone === "danger" ? "bg-n-danger text-white" : it.tone === "info" ? "bg-n-info-soft text-n-info-ink" : "text-n-text-3",
            )}
          >
            {formatNumber(it.badge)}
          </span>
        )}
      </button>
    );
  };

  const seasons: { v: Season; label: string; icon: ReactNode }[] = [
    { v: "spring", label: "春", icon: <IcBlossom size={16} /> },
    { v: "summer", label: "夏", icon: <IcSun size={16} /> },
    { v: "autumn", label: "秋", icon: <IcMaple size={16} /> },
    { v: "winter", label: "冬", icon: <IcSnow size={16} /> },
  ];

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-n-bg text-n-text">
      <aside className="flex w-[236px] shrink-0 flex-col border-r border-n-line bg-n-surface max-[1180px]:w-[208px]" aria-label="主导航">
        <div className="flex items-center gap-2.5 px-5 pt-5 pb-4">
          <span className="flex size-10 items-center justify-center rounded-[13px] bg-n-accent text-n-on-accent shadow-[var(--n-shadow-1)]">
            <IcSprout size={24} />
          </span>
          <span className="leading-tight">
            <span className="block text-[15.5px] font-bold tracking-tight">星露谷模组管家</span>
            <span className="block text-[11.5px] text-n-text-3">v1.2 · 便携版</span>
          </span>
        </div>
        <nav className="flex-1 space-y-1 overflow-y-auto px-3">
          {main.map(navBtn)}
          <p className="px-3 pt-5 pb-1.5 text-[12px] font-semibold text-n-text-3">进阶</p>
          {more.map(navBtn)}
          {navBtn({ id: "settings", label: "设置", icon: <IcGear /> })}
        </nav>
        <div className="m-3 rounded-[14px] border border-n-line bg-n-bg/60 p-3">
          <p className="mb-2 text-[12px] font-semibold text-n-text-3">季节主题</p>
          <div className="flex items-center gap-1" role="radiogroup" aria-label="季节主题">
            {seasons.map((s) => {
              const cur = ap.resolvedSeason === s.v;
              return (
                <button
                  key={s.v}
                  type="button"
                  role="radio"
                  aria-checked={cur}
                  aria-label={`${s.label}季主题`}
                  title={`${s.label}季`}
                  onClick={() => setAppearance({ season: s.v })}
                  className={cx(
                    "flex size-8 items-center justify-center rounded-full transition-colors",
                    cur ? "bg-n-season text-white" : "text-n-text-3 hover:bg-n-sunk hover:text-n-text",
                  )}
                >
                  {s.icon}
                </button>
              );
            })}
            <span className="mx-1 h-5 w-px bg-n-line" />
            <button
              type="button"
              onClick={() => setAppearance({ mode: ap.resolvedMode === "dark" ? "light" : "dark" })}
              aria-label={ap.resolvedMode === "dark" ? "切换到浅色" : "切换到深色"}
              title={ap.resolvedMode === "dark" ? "白天" : "夜晚"}
              className="flex size-8 items-center justify-center rounded-full text-n-text-3 hover:bg-n-sunk hover:text-n-text"
            >
              {ap.resolvedMode === "dark" ? <SunMedium className="size-4" /> : <Moon className="size-4" />}
            </button>
          </div>
        </div>
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBarA />
        <main className="relative flex min-h-0 flex-1 flex-col overflow-hidden">{children}</main>
      </div>
    </div>
  );
}

function TopBarA() {
  const { navigate, profiles, view } = useApp();
  const L = useLaunch();
  const active = profiles.find((p) => p.is_active);
  const running = L.gameRunning || L.launch.phase === "starting";
  return (
    <header className="flex h-16 shrink-0 items-center gap-3 px-6">
      {view !== "library" && (
      <button
        type="button"
        onClick={() => {
          navigate("library");
          window.setTimeout(() => document.querySelector<HTMLInputElement>("[data-mod-search]")?.focus(), 60);
        }}
        className="flex h-10 w-full max-w-[420px] items-center gap-2.5 rounded-full border border-n-line bg-n-surface px-4 text-left text-[13.5px] text-n-text-3 shadow-[var(--n-shadow-1)] transition-colors hover:border-n-line-strong"
      >
        <Search className="size-4" />
        <span className="flex-1 truncate">搜模组：中文名、英文名、作者、拼音首字母…</span>
        <Kbd>Ctrl</Kbd>
        <Kbd>K</Kbd>
      </button>
      )}
      <div className="flex-1" />
      {active && (
        <button
          type="button"
          onClick={() => navigate("profiles")}
          className="hidden h-10 items-center gap-2 rounded-full border border-n-line bg-n-surface px-3.5 text-[13px] text-n-text-2 shadow-[var(--n-shadow-1)] hover:border-n-line-strong lg:flex"
          title="当前玩法方案"
        >
          <span className="size-2.5 rounded-full" style={{ background: active.color }} />
          <span className="max-w-[160px] truncate font-medium text-n-text">{active.name}</span>
        </button>
      )}
      {view !== "overview" &&
        (running ? (
          <span className="flex h-10 items-center gap-2 rounded-full bg-n-accent-soft px-4 text-[13px] font-semibold text-n-accent">
            <span className="size-2 animate-pulse rounded-full bg-n-accent" />
            {L.launch.phase === "ready" ? "游戏进行中" : `加载中 ${L.pct}%`}
          </span>
        ) : (
          <button
            type="button"
            onClick={L.start}
            disabled={L.launching}
            className="flex h-10 items-center gap-2 rounded-full bg-n-accent px-5 text-[14px] font-bold text-n-on-accent shadow-[var(--n-shadow-1)] hover:bg-n-accent-hover disabled:opacity-60"
          >
            <Play className="size-4 fill-current" />
            开始游戏
          </button>
        ))}
    </header>
  );
}
