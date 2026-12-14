// 应用外壳：左侧导航（季节主题 / 深浅色）+ 顶栏（搜索、检查更新、玩法方案、开始游戏）+ 底部状态条
import { useEffect, useState, type ReactNode } from "react";
import { Check, ChevronDown, ChevronsLeft, ChevronsRight, CloudDownload, LoaderCircle, Monitor, Moon, Play, Search, Settings2, SunMedium, Wand2 } from "lucide-react";
import type { ModProfile } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp, type ViewId } from "../lib/app-context";
import { cx, formatNumber } from "../lib/format";
import { Popover, useToast } from "../components/overlays";
import { ProfileSwitchDialog } from "../components/ProfileSwitchDialog";
import { setAppearance, useAppearance, type ModePref, type Season } from "./theme";
import { Kbd, NSwitch } from "./kit";
import { useLaunch } from "./model";
import { setUi } from "./ui-store";
import { StatusStrip } from "./StatusStrip";
import { IcAid, IcBlossom, IcCan, IcCompass, IcGear, IcHome, IcHourglass, IcMaple, IcScroll, IcSeeds, IcSnow, IcSprout, IcSun, IcZh } from "./icons";

interface Item {
  id: ViewId;
  label: string;
  icon: ReactNode;
  badge?: number;
  tone?: "danger" | "info" | "neutral";
  hint?: string;
}

export const NAV_LABEL: Record<ViewId, string> = {
  overview: "首页",
  library: "我的模组",
  search: "发现新模组",
  updates: "更新与安装",
  diagnostics: "问题修复",
  profiles: "玩法方案",
  workshop: "汉化中心",
  history: "后悔药",
  settings: "设置",
};

export function Shell({ children }: { children: ReactNode }) {
  const { view, navigate, overview, profiles, health } = useApp();
  const ap = useAppearance();
  const c = overview?.counts;
  const fix = c ? c.missing_deps_count + c.smapi_error_count + c.duplicate_ids_count : 0;
  const [collapsed, setCollapsed] = useState(() => window.innerWidth < 1100);
  const main: Item[] = [
    { id: "overview", label: NAV_LABEL.overview, icon: <IcHome /> },
    { id: "library", label: NAV_LABEL.library, icon: <IcSeeds />, badge: c?.total_suites, tone: "neutral" },
    { id: "search", label: NAV_LABEL.search, icon: <IcCompass />, hint: "去 N 网找新模组，连汉化一起装" },
    { id: "updates", label: NAV_LABEL.updates, icon: <IcCan />, badge: c ? c.base_updatable + c.translation_only_update + c.staged_archives : undefined, tone: "info", hint: "有新版本的模组 + 下载好待安装的压缩包" },
    { id: "diagnostics", label: NAV_LABEL.diagnostics, icon: <IcAid />, badge: fix || undefined, tone: "danger", hint: "缺前置、报错、装重复" },
  ];
  const more: Item[] = [
    { id: "profiles", label: NAV_LABEL.profiles, icon: <IcScroll />, badge: profiles.length || undefined, tone: "neutral", hint: "不同存档用不同的模组组合、农场地图多选一、存档备份" },
    { id: "workshop", label: NAV_LABEL.workshop, icon: <IcZh />, badge: c?.overlay_unpaired || undefined, tone: "neutral", hint: "汉化来源绑定、词条补翻" },
    { id: "history", label: NAV_LABEL.history, icon: <IcHourglass />, badge: c?.trash_count || undefined, tone: "neutral", hint: "撤销操作、找回卸载的模组、里程碑快照" },
    { id: "settings", label: NAV_LABEL.settings, icon: <IcGear /> },
  ];

  // 全局快捷键：Ctrl+K 命令面板；Ctrl+F 我的模组搜索；Alt+1..9 切换页面
  useEffect(() => {
    const order: ViewId[] = ["overview", "library", "search", "updates", "diagnostics", "profiles", "workshop", "history", "settings"];
    const onKey = (e: KeyboardEvent) => {
      const k = e.key.toLowerCase();
      if ((e.ctrlKey || e.metaKey) && k === "k") {
        e.preventDefault();
        setUi({ palette: true });
      } else if ((e.ctrlKey || e.metaKey) && k === "f") {
        e.preventDefault();
        if (view !== "library") navigate("library");
        window.setTimeout(() => document.querySelector<HTMLInputElement>("[data-mod-search]")?.focus(), 60);
      } else if (e.altKey && /^[1-9]$/.test(e.key)) {
        e.preventDefault();
        navigate(order[Number(e.key) - 1]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate, view]);

  const navBtn = (it: Item, idx: number) => {
    const active = view === it.id;
    return (
      <button
        key={it.id}
        type="button"
        onClick={() => navigate(it.id)}
        aria-current={active ? "page" : undefined}
        aria-label={collapsed ? `${it.label}${it.badge ? `（${it.badge}）` : ""}` : undefined}
        title={collapsed ? it.label : it.hint ? `${it.hint}（Alt+${idx}）` : `Alt+${idx}`}
        className={cx(
          "group relative flex h-11 w-full items-center gap-3 rounded-[12px] text-left text-[14.5px] font-medium transition-colors",
          collapsed ? "justify-center px-0" : "px-3",
          active ? "bg-n-season-soft text-n-text" : "text-n-text-2 hover:bg-n-sunk hover:text-n-text",
        )}
      >
        {active && <span className="absolute top-2.5 bottom-2.5 left-0 w-[3px] rounded-r-full bg-n-season" aria-hidden />}
        <span className={cx("shrink-0 transition-colors", active ? "text-n-season-ink" : "text-n-text-3 group-hover:text-n-text-2")}>{it.icon}</span>
        {!collapsed && <span className="min-w-0 flex-1 truncate">{it.label}</span>}
        {it.badge != null && it.badge > 0 && (!collapsed || it.tone === "danger") && (
          <span
            className={cx(
              "num rounded-full text-[11.5px] leading-[20px] font-semibold",
              collapsed ? "absolute top-0.5 right-1 min-w-[18px] px-1 text-[10px] leading-[16px]" : "px-2",
              it.tone === "danger" ? "bg-n-danger text-n-on-danger" : it.tone === "info" ? "bg-n-info-soft text-n-info-ink" : "text-n-text-3",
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
  const modes: { v: ModePref; label: string; icon: ReactNode }[] = [
    { v: "system", label: "跟随系统", icon: <Monitor className="size-4" /> },
    { v: "light", label: "白天（浅色）", icon: <SunMedium className="size-4" /> },
    { v: "dark", label: "夜晚（深色）", icon: <Moon className="size-4" /> },
  ];

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-n-bg text-n-text">
      <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-[100] focus:rounded-lg focus:bg-n-raised focus:px-3 focus:py-2">
        跳到主要内容
      </a>
      <aside className={cx("flex shrink-0 flex-col border-r border-n-line bg-n-surface transition-[width] duration-200", collapsed ? "w-[72px]" : "w-[228px]")}>
        <div className={cx("flex items-center gap-2.5 pt-5 pb-4", collapsed ? "justify-center px-0" : "px-5")}>
          <span className="flex size-10 shrink-0 items-center justify-center rounded-[13px] bg-n-accent text-n-on-accent shadow-[var(--n-shadow-1)]">
            <IcSprout size={24} />
          </span>
          {!collapsed && (
            <span className="min-w-0 leading-tight">
              <span className="block truncate text-[15.5px] font-bold tracking-tight">星露谷模组管家</span>
              <span className="block text-[11.5px] text-n-text-3">v{health?.version ?? "1.2.0"} · 便携版</span>
            </span>
          )}
        </div>
        <nav aria-label="主导航" className={cx("scroll-thin flex-1 space-y-1 overflow-y-auto", collapsed ? "px-2" : "px-3")}>
          {main.map((it, i) => navBtn(it, i + 1))}
          {collapsed ? <div className="mx-3 my-3 h-px bg-n-line" /> : <p className="px-3 pt-5 pb-1.5 text-[12px] font-semibold text-n-text-3">进阶</p>}
          {more.map((it, i) => navBtn(it, i + 6))}
        </nav>
        {collapsed ? (
          <div className="flex flex-col items-center gap-1 py-3">
            <button
              type="button"
              aria-label={ap.resolvedMode === "dark" ? "切换到浅色" : "切换到深色"}
              onClick={() => setAppearance({ mode: ap.resolvedMode === "dark" ? "light" : "dark" })}
              className="grid size-9 place-items-center rounded-full text-n-text-3 hover:bg-n-sunk hover:text-n-text"
            >
              {ap.resolvedMode === "dark" ? <SunMedium className="size-4" /> : <Moon className="size-4" />}
            </button>
            <button type="button" aria-label="展开导航" onClick={() => setCollapsed(false)} className="grid size-9 place-items-center rounded-full text-n-text-3 hover:bg-n-sunk hover:text-n-text">
              <ChevronsRight className="size-4" />
            </button>
          </div>
        ) : (
          <div className="m-3 space-y-2.5 rounded-[14px] border border-n-line bg-n-bg/60 p-3">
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
                    title={`${s.label}季主题${ap.season === "auto" ? "（当前按月份自动）" : ""}`}
                    onClick={() => setAppearance({ season: s.v })}
                    className={cx("flex size-8 items-center justify-center rounded-full transition-colors", cur ? "bg-n-season text-white" : "text-n-text-3 hover:bg-n-sunk hover:text-n-text")}
                  >
                    {s.icon}
                  </button>
                );
              })}
              <span className="flex-1" />
              <button type="button" aria-label="收起导航" title="收起导航" onClick={() => setCollapsed(true)} className="grid size-8 place-items-center rounded-full text-n-text-3 hover:bg-n-sunk hover:text-n-text">
                <ChevronsLeft className="size-4" />
              </button>
            </div>
            <div className="flex rounded-full bg-n-sunk p-0.5" role="radiogroup" aria-label="深浅色">
              {modes.map((m) => (
                <button
                  key={m.v}
                  type="button"
                  role="radio"
                  aria-checked={ap.mode === m.v}
                  aria-label={m.label}
                  title={m.label}
                  onClick={() => setAppearance({ mode: m.v })}
                  className={cx("flex h-7 flex-1 items-center justify-center rounded-full transition-colors", ap.mode === m.v ? "bg-n-surface text-n-text shadow-[var(--n-shadow-1)]" : "text-n-text-3 hover:text-n-text")}
                >
                  {m.icon}
                </button>
              ))}
            </div>
          </div>
        )}
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar />
        <main id="main" tabIndex={-1} className="relative flex min-h-0 flex-1 flex-col overflow-hidden outline-none">
          {children}
        </main>
        <StatusStrip />
      </div>
    </div>
  );
}

function TopBar() {
  const { navigate, profiles, view, overview, bump, setLastScanMs, settings, gameRunning } = useApp();
  const toast = useToast();
  const L = useLaunch();
  const active = profiles.find((p) => p.is_active);
  const running = L.gameRunning || L.launch.phase === "starting";
  const [profileOpen, setProfileOpen] = useState(false);
  const [launchOpen, setLaunchOpen] = useState(false);
  const [switchTarget, setSwitchTarget] = useState<ModProfile | null>(null);
  const [checking, setChecking] = useState(false);
  const c = overview?.counts;
  const upd = c ? c.base_updatable + c.translation_only_update : 0;
  const problems = c ? c.missing_deps_count + c.smapi_error_count : 0;

  const checkUpdates = async () => {
    setChecking(true);
    try {
      const r = await api.scanMods({ check_remote: true, check_paired_translations: true, check_smapi: true });
      setLastScanMs(r.scan_ms);
      const cc = r.overview.counts;
      const n = cc.base_updatable + cc.translation_only_update;
      toast.push({
        tone: "success",
        title: n ? `发现 ${n} 个模组有新版本` : "所有模组都是最新的",
        message: n ? (cc.translation_lagging ? `其中 ${cc.translation_lagging} 个的汉化还没跟上` : "本体和汉化会成对更新") : undefined,
        action: n ? { label: "去更新", onClick: () => navigate("updates", { tab: "queue" }) } : undefined,
      });
      bump();
    } catch (e) {
      toast.error("检查更新没成功", e);
    } finally {
      setChecking(false);
    }
  };

  return (
    <header className="flex h-16 shrink-0 items-center gap-2.5 px-6">
      <button
        type="button"
        onClick={() => setUi({ palette: true })}
        className="flex h-10 w-full max-w-[420px] min-w-[180px] items-center gap-2.5 rounded-full border border-n-line bg-n-surface px-4 text-left text-[13.5px] text-n-text-3 shadow-[var(--n-shadow-1)] transition-colors hover:border-n-line-strong"
        aria-label="搜索模组或功能（Ctrl+K）"
      >
        <Search className="size-4 shrink-0" />
        <span className="flex-1 truncate">搜模组、找功能…</span>
        <span className="hidden items-center gap-1 md:flex">
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
        </span>
      </button>
      <div className="flex-1" />
      <button
        type="button"
        onClick={checkUpdates}
        disabled={checking}
        className="flex h-10 items-center gap-2 rounded-full border border-n-line bg-n-surface px-3.5 text-[13.5px] font-medium text-n-text-2 shadow-[var(--n-shadow-1)] hover:border-n-line-strong hover:text-n-text disabled:opacity-70"
        title="查询所有模组、汉化和 SMAPI 有没有新版本"
      >
        {checking ? <LoaderCircle className="size-4 animate-spin" /> : <CloudDownload className="size-4" />}
        <span className="max-[1180px]:hidden">{checking ? "正在检查…" : "检查更新"}</span>
        {upd > 0 && !checking && <span className="num rounded-full bg-n-info-soft px-1.5 text-[11.5px] leading-[18px] font-semibold text-n-info-ink">{upd}</span>}
      </button>
      <div className="relative">
        <button
          type="button"
          onClick={() => setProfileOpen((v) => !v)}
          aria-expanded={profileOpen}
          aria-haspopup="menu"
          className="flex h-10 max-w-[230px] items-center gap-2 rounded-full border border-n-line bg-n-surface px-3.5 text-[13.5px] text-n-text-2 shadow-[var(--n-shadow-1)] hover:border-n-line-strong"
          title="当前玩法方案：点击切换"
        >
          <span className="size-2.5 shrink-0 rounded-full" style={{ background: active?.color ?? "var(--n-text-4)" }} />
          <span className="min-w-0 truncate font-medium text-n-text max-[1180px]:max-w-[90px]">{active?.name ?? "未选方案"}</span>
          <ChevronDown className="size-3.5 shrink-0" />
        </button>
        <Popover open={profileOpen} onClose={() => setProfileOpen(false)} anchorClass="right-0 top-full mt-2" className="w-[320px]">
          <p className="px-4 pt-3 pb-1 text-[12px] font-semibold text-n-text-3">切换玩法方案（切换前会先告诉你哪些模组会变化）</p>
          <ul className="max-h-[320px] overflow-y-auto p-1.5" role="menu">
            {profiles.map((p) => (
              <li key={p.id}>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setProfileOpen(false);
                    if (!p.is_active) setSwitchTarget(p);
                  }}
                  className={cx("flex w-full items-center gap-3 rounded-[12px] px-3 py-2.5 text-left", p.is_active ? "bg-n-accent-soft" : "hover:bg-n-sunk")}
                >
                  <span className="h-8 w-1.5 shrink-0 rounded-full" style={{ background: p.color }} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[14px] font-medium">{p.name}</span>
                    <span className="block truncate text-[12px] text-n-text-3">{p.bound_save_folder ? `绑定存档 ${p.bound_save_folder.split("_")[0]}` : p.description || "未绑定存档"}</span>
                  </span>
                  {p.is_active && <Check className="size-4 shrink-0 text-n-accent" />}
                </button>
              </li>
            ))}
          </ul>
          <div className="border-t border-n-line p-1.5">
            <button type="button" onClick={() => (setProfileOpen(false), navigate("profiles", { tab: "profiles" }))} className="flex w-full items-center gap-2 rounded-[10px] px-3 py-2 text-[13px] font-medium text-n-text-2 hover:bg-n-sunk">
              <Settings2 className="size-4" /> 管理方案与存档绑定
            </button>
            <button type="button" onClick={() => (setProfileOpen(false), navigate("profiles", { tab: "wizard" }))} className="flex w-full items-center gap-2 rounded-[10px] px-3 py-2 text-[13px] font-medium text-n-text-2 hover:bg-n-sunk">
              <Wand2 className="size-4" /> 为新存档建一套方案（选农场地图 / 美化）
            </button>
          </div>
        </Popover>
      </div>
      {view !== "overview" &&
        (running ? (
          <button
            type="button"
            onClick={() => L.launch.errors > 0 && navigate("diagnostics", { tab: "log" })}
            className="flex h-10 items-center gap-2 rounded-full bg-n-accent-soft px-4 text-[13.5px] font-semibold text-n-accent"
          >
            <span className="size-2 animate-pulse rounded-full bg-n-accent" />
            {L.launch.phase === "ready" ? "游戏进行中" : L.launch.phase === "starting" ? "正在启动…" : `加载中 ${L.pct}%`}
            {L.launch.phase === "ready" && L.launch.errors > 0 && <span className="num rounded-full bg-n-danger px-1.5 text-[11.5px] text-n-on-danger">{L.launch.errors} 处报错</span>}
          </button>
        ) : (
          <div className="relative flex">
            <button
              type="button"
              onClick={L.start}
              disabled={L.launching || gameRunning}
              className="relative flex h-10 items-center gap-2 rounded-l-full bg-n-accent pr-3 pl-4 text-[14px] font-bold text-n-on-accent shadow-[var(--n-shadow-1)] hover:bg-n-accent-hover disabled:opacity-60"
              title={`开始游戏 · 加载 ${L.enabled} 个模组`}
            >
              {L.launching ? <LoaderCircle className="size-4 animate-spin" /> : <Play className="size-4 fill-current" />}
              开始游戏
              {problems > 0 && <span className="absolute -top-0.5 right-0 size-2.5 rounded-full bg-n-danger ring-2 ring-n-bg" aria-label={`${problems} 个问题`} />}
            </button>
            <button
              type="button"
              aria-label="开始游戏的选项"
              aria-expanded={launchOpen}
              onClick={() => setLaunchOpen((v) => !v)}
              className="flex h-10 items-center rounded-r-full border-l border-black/10 bg-n-accent pr-3 pl-2 text-n-on-accent hover:bg-n-accent-hover"
            >
              <ChevronDown className="size-4" />
            </button>
            <Popover open={launchOpen} onClose={() => setLaunchOpen(false)} anchorClass="right-0 top-full mt-2" className="w-[320px]">
              <LaunchOptions L={L} problems={problems} args={settings?.launch_args} bound={active?.bound_save_folder ?? null} onFix={() => (setLaunchOpen(false), navigate("diagnostics"))} />
            </Popover>
          </div>
        ))}
      <ProfileSwitchDialog profile={switchTarget} onClose={() => setSwitchTarget(null)} />
    </header>
  );
}

export function LaunchOptions({
  L,
  problems,
  args,
  bound,
  onFix,
}: {
  L: ReturnType<typeof useLaunch>;
  problems: number;
  args?: string;
  bound: string | null;
  onFix: () => void;
}) {
  return (
    <div className="space-y-3 p-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-[14px] font-semibold">开玩前自动备份存档</p>
          <p className="mt-0.5 text-[12.5px] text-n-text-3">{bound ? `会备份「${bound.split("_")[0]}」这个存档` : "当前方案没有绑定存档，不会备份"}</p>
        </div>
        <NSwitch checked={L.backupOn} onChange={L.setBackupPref} label="开玩前自动备份存档" />
      </div>
      <div className="rounded-[12px] bg-n-bg px-3 py-2.5 text-[13px] text-n-text-2">
        <p>
          这次会加载 <b className="num text-n-text">{formatNumber(L.enabled)}</b> 个模组
        </p>
        {problems > 0 && (
          <button type="button" className="mt-1 font-medium text-n-danger hover:underline" onClick={onFix}>
            有 {problems} 个模组可能不工作，开玩前先看看 →
          </button>
        )}
        {args && (
          <details className="mt-1 text-[12px] text-n-text-3">
            <summary className="cursor-pointer">高级：启动参数</summary>
            <code className="num">{args}</code>
          </details>
        )}
      </div>
    </div>
  );
}

