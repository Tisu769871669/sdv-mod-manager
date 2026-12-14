// 方向 B · 现代精品 · 应用外壳（顶部导航 + 全宽内容）
import { useEffect, useRef, useState, type ReactNode } from "react";
import { ChevronDown, Moon, Play, Search, SunMedium } from "lucide-react";
import { useApp, type ViewId } from "../../lib/app-context";
import { cx } from "../../lib/format";
import { setAppearance, useAppearance } from "../theme";
import { Kbd } from "../kit";
import { useLaunch } from "../model";

const MAIN: { id: ViewId; label: string }[] = [
  { id: "overview", label: "首页" },
  { id: "library", label: "我的模组" },
  { id: "search", label: "发现" },
  { id: "updates", label: "更新与安装" },
  { id: "diagnostics", label: "问题修复" },
];
const MORE: { id: ViewId; label: string; desc: string }[] = [
  { id: "profiles", label: "玩法方案", desc: "不同存档用不同的模组组合" },
  { id: "workshop", label: "汉化中心", desc: "汉化来源、词条补翻" },
  { id: "history", label: "后悔药", desc: "撤销操作、找回卸载的模组" },
  { id: "settings", label: "设置", desc: "路径、账号、外观" },
];

export function ShellB({ children }: { children: ReactNode }) {
  const { view, navigate, overview } = useApp();
  const ap = useAppearance();
  const L = useLaunch();
  const c = overview?.counts;
  const [moreOpen, setMoreOpen] = useState(false);
  const moreRef = useRef<HTMLDivElement>(null);
  const badge: Partial<Record<ViewId, { n: number; tone: "danger" | "info" }>> = c
    ? {
        updates: { n: c.base_updatable + c.translation_only_update + c.staged_archives, tone: "info" },
        diagnostics: { n: c.missing_deps_count + c.smapi_error_count + c.duplicate_ids_count, tone: "danger" },
      }
    : {};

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

  useEffect(() => {
    if (!moreOpen) return;
    const close = (e: MouseEvent) => !moreRef.current?.contains(e.target as Node) && setMoreOpen(false);
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [moreOpen]);

  const running = L.gameRunning || L.launch.phase === "starting";
  const moreActive = MORE.some((m) => m.id === view);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-n-bg text-n-text">
      <header className="relative z-30 flex h-[60px] shrink-0 items-center gap-6 border-b border-n-line bg-n-bg/85 px-6 backdrop-blur-xl">
        <div className="flex items-center gap-2.5">
          <span className="grid size-8 place-items-center rounded-[9px] bg-gradient-to-br from-n-accent to-[color-mix(in_srgb,var(--n-accent)_40%,var(--n-info))] text-n-on-accent">
            <svg viewBox="0 0 24 24" className="size-[18px]" fill="currentColor" aria-hidden>
              <path d="M12 21c-.6 0-1-.4-1-1v-6.2C7.6 13.6 5 11.3 5 7.5V6.6c0-.3.3-.6.6-.6C9 6 11.3 7.9 12 10.7 12.7 7.9 15 6 18.4 6c.3 0 .6.3.6.6v.9c0 3.8-2.6 6.1-6 6.3V20c0 .6-.4 1-1 1z" />
            </svg>
          </span>
          <span className="text-[15px] font-semibold tracking-tight max-[1100px]:hidden">Stardew 模组管家</span>
        </div>
        <nav className="flex h-full items-center gap-1" aria-label="主导航">
          {MAIN.map((m) => {
            const active = view === m.id;
            const b = badge[m.id];
            return (
              <button
                key={m.id}
                type="button"
                onClick={() => navigate(m.id)}
                aria-current={active ? "page" : undefined}
                className={cx(
                  "relative flex h-full items-center gap-1.5 px-3 text-[14px] font-medium transition-colors",
                  active ? "text-n-text" : "text-n-text-3 hover:text-n-text",
                )}
              >
                {m.label}
                {b && b.n > 0 && (
                  <span className={cx("num min-w-[18px] rounded-full px-1.5 text-center text-[11px] leading-[18px] font-semibold", b.tone === "danger" ? "bg-n-danger text-white" : "bg-n-info-soft text-n-info-ink")}>
                    {b.n}
                  </span>
                )}
                {active && <span className="absolute inset-x-3 bottom-0 h-[2px] rounded-full bg-n-accent" />}
              </button>
            );
          })}
          <div ref={moreRef} className="relative h-full">
            <button
              type="button"
              aria-expanded={moreOpen}
              onClick={() => setMoreOpen((v) => !v)}
              className={cx("relative flex h-full items-center gap-1 px-3 text-[14px] font-medium", moreActive ? "text-n-text" : "text-n-text-3 hover:text-n-text")}
            >
              {moreActive ? MORE.find((m) => m.id === view)?.label : "更多"}
              <ChevronDown className="size-3.5" />
              {moreActive && <span className="absolute inset-x-3 bottom-0 h-[2px] rounded-full bg-n-accent" />}
            </button>
            {moreOpen && (
              <div className="absolute top-full left-0 mt-1 w-[280px] animate-pop-in rounded-[var(--n-radius-lg)] border border-n-line bg-n-raised p-1.5 shadow-[var(--n-shadow-2)]">
                {MORE.map((m) => (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => {
                      navigate(m.id);
                      setMoreOpen(false);
                    }}
                    className="block w-full rounded-[10px] px-3 py-2 text-left hover:bg-n-sunk"
                  >
                    <span className="block text-[14px] font-medium">{m.label}</span>
                    <span className="block text-[12.5px] text-n-text-3">{m.desc}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </nav>
        <div className="flex-1" />
        <button
          type="button"
          onClick={() => {
            navigate("library");
            window.setTimeout(() => document.querySelector<HTMLInputElement>("[data-mod-search]")?.focus(), 60);
          }}
          className="flex h-9 w-[260px] items-center gap-2 rounded-[9px] border border-n-line bg-n-surface px-3 text-[13px] text-n-text-3 transition-colors hover:border-n-line-strong max-[1280px]:w-[180px]"
        >
          <Search className="size-4" />
          <span className="flex-1 truncate text-left">搜索模组</span>
          <Kbd>Ctrl K</Kbd>
        </button>
        <button
          type="button"
          onClick={() => setAppearance({ mode: ap.resolvedMode === "dark" ? "light" : "dark" })}
          aria-label={ap.resolvedMode === "dark" ? "切换到浅色" : "切换到深色"}
          className="grid size-9 place-items-center rounded-[9px] text-n-text-3 hover:bg-n-surface hover:text-n-text"
        >
          {ap.resolvedMode === "dark" ? <SunMedium className="size-[18px]" /> : <Moon className="size-[18px]" />}
        </button>
        {view !== "overview" &&
          (running ? (
            <span className="flex h-9 items-center gap-2 rounded-full border border-n-accent-line bg-n-accent-soft px-4 text-[13px] font-semibold text-n-accent">
              <span className="size-2 animate-pulse rounded-full bg-n-accent" />
              {L.launch.phase === "ready" ? "游戏中" : `加载 ${L.pct}%`}
            </span>
          ) : (
            <button
              type="button"
              onClick={L.start}
              disabled={L.launching}
              className="flex h-9 items-center gap-2 rounded-full bg-n-accent px-4 text-[13.5px] font-semibold text-n-on-accent hover:bg-n-accent-hover disabled:opacity-60"
            >
              <Play className="size-3.5 fill-current" />
              开始游戏
            </button>
          ))}
      </header>
      <main className="relative flex min-h-0 flex-1 flex-col overflow-hidden">{children}</main>
    </div>
  );
}
