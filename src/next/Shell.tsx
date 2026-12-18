// 应用外壳（参照 Win11「设置」）：窗口框架（侧栏 + 顶部区域）是材质层，可透出 Mica；
// 内容放在不透明的圆角底板上，顶栏以半透明材质压在底板内容之上。
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  BookMarked,
  BookUser,
  Boxes,
  ChevronDown,
  CircleArrowDown,
  Compass,
  History,
  House,
  Languages,
  LoaderCircle,
  Monitor,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Play,
  Search,
  Settings,
  Settings2,
  Sprout,
  Stethoscope,
  Sun,
  Wand2,
} from "lucide-react";
import type { ModProfile } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp, type ViewId } from "../lib/app-context";
import { cx, formatNumber } from "../lib/format";
import { Popover, useToast } from "../components/overlays";
import { ProfileSwitchDialog } from "../components/ProfileSwitchDialog";
import { Button, Kbd, Menu, MenuItem, MenuSeparator, Num, Switch, Tooltip } from "../components/ui";
import { setAppearance, useAppearance, type ModePref, type Season } from "./theme";
import { updatableCount, useLaunch } from "./model";
import { setUi } from "./ui-store";
import { StatusStrip } from "./StatusStrip";
import { version as APP_VERSION } from "../../package.json";

interface Item {
  id: ViewId;
  label: string;
  icon: ReactNode;
  badge?: number;
  alert?: boolean;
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
  npcs: "角色图鉴",
};

export const SEASON_SWATCH: Record<Season, string> = { spring: "var(--color-season-spring)", summer: "var(--color-season-summer)", autumn: "var(--color-season-autumn)", winter: "var(--color-season-winter)" };
export const SEASON_LABEL: Record<Season, string> = { spring: "春", summer: "夏", autumn: "秋", winter: "冬" };

export function Shell({ children }: { children: ReactNode }) {
  const { view, navigate, overview, profiles, health } = useApp();
  const ap = useAppearance();
  const c = overview?.counts;
  const fix = c ? c.missing_deps_count + c.smapi_error_count + c.duplicate_ids_count : 0;
  const [collapsed, setCollapsed] = useState(() => window.innerWidth < 1100);
  const under = useScrolledUnderBar(view);
  const main: Item[] = [
    { id: "overview", label: NAV_LABEL.overview, icon: <House /> },
    { id: "library", label: NAV_LABEL.library, icon: <Boxes />, badge: c?.total_suites },
    { id: "npcs", label: NAV_LABEL.npcs, icon: <BookUser />, hint: "按角色看：谁被哪些模组改了立绘、对话、日程，美化图并排对比" },
    { id: "search", label: NAV_LABEL.search, icon: <Compass />, hint: "去 N 网找新模组，连汉化一起装" },
    { id: "updates", label: NAV_LABEL.updates, icon: <CircleArrowDown />, badge: c ? updatableCount(c) || undefined : undefined, hint: "有新版本的模组（不含已暂缓的）" },
    { id: "diagnostics", label: NAV_LABEL.diagnostics, icon: <Stethoscope />, badge: fix || undefined, alert: fix > 0, hint: "缺前置、报错、装重复" },
  ];
  const more: Item[] = [
    { id: "profiles", label: NAV_LABEL.profiles, icon: <BookMarked />, badge: profiles.length || undefined, hint: "不同存档用不同的模组组合、农场地图多选一、存档备份" },
    { id: "workshop", label: NAV_LABEL.workshop, icon: <Languages />, badge: c?.overlay_unpaired || undefined, hint: "汉化来源绑定、词条补翻" },
    { id: "history", label: NAV_LABEL.history, icon: <History />, badge: c?.trash_count || undefined, hint: "撤销操作、找回卸载的模组、里程碑存档" },
    { id: "settings", label: NAV_LABEL.settings, icon: <Settings /> },
  ];

  // 全局快捷键：Ctrl+K 命令面板；Ctrl+F 我的模组搜索；Alt+1..9 切换页面
  useEffect(() => {
    // 与侧栏顺序一致（Alt+数字 = 侧栏第几项）
    const order: ViewId[] = ["overview", "library", "npcs", "search", "updates", "diagnostics", "profiles", "workshop", "history"];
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
    const btn = (
      <button
        key={it.id}
        type="button"
        onClick={() => navigate(it.id)}
        aria-current={active ? "page" : undefined}
        aria-label={collapsed ? `${it.label}${it.badge ? `（${it.badge}）` : ""}` : undefined}
        title={collapsed ? undefined : it.hint ? `${it.hint}${idx <= 9 ? `（Alt+${idx}）` : ""}` : idx <= 9 ? `Alt+${idx}` : undefined}
        className={cx(
          "group relative flex h-9 w-full items-center gap-3 rounded-sm text-left text-callout transition-colors duration-150 [&_svg]:size-[18px]",
          collapsed ? "justify-center px-0" : "px-3",
          active ? "bg-fill-2 font-medium text-ink" : "text-ink-2 hover:bg-fill hover:text-ink",
        )}
      >
        {active && <span className="absolute top-1/2 left-0 h-4 w-[3px] -translate-y-1/2 rounded-full bg-accent" aria-hidden />}
        <span className={cx("relative shrink-0", active ? "text-accent-ink" : "text-ink-3 group-hover:text-ink-2")}>
          {it.icon}
          {/* 收起时数字放不下，只用红点提示「有要处理的」；红点钉在图标右上角 */}
          {collapsed && it.alert && <span className="absolute -top-0.5 -right-1 size-1.5 rounded-full bg-danger" aria-hidden />}
        </span>
        {!collapsed && <span className="min-w-0 flex-1 truncate">{it.label}</span>}
        {it.badge != null && it.badge > 0 && !collapsed && <Num value={formatNumber(it.badge)} className={cx("shrink-0 text-caption", it.alert ? "font-semibold text-danger" : "text-ink-4")} />}
      </button>
    );
    return collapsed ? (
      <Tooltip
        key={it.id}
        side="right"
        className="flex w-full"
        label={
          <span className="flex items-center gap-2 whitespace-nowrap">
            {it.label}
            {it.badge != null && it.badge > 0 && <span className={cx("num", it.alert ? "font-semibold text-danger" : "text-ink-3")}>{formatNumber(it.badge)}</span>}
            {idx <= 9 && <span className="text-ink-4">Alt+{idx}</span>}
          </span>
        }
      >
        {btn}
      </Tooltip>
    ) : (
      btn
    );
  };

  const modes: { v: ModePref; label: string; icon: ReactNode }[] = [
    { v: "system", label: "跟随系统", icon: <Monitor className="size-3.5" /> },
    { v: "light", label: "浅色", icon: <Sun className="size-3.5" /> },
    { v: "dark", label: "深色", icon: <Moon className="size-3.5" /> },
  ];

  return (
    <div className="flex h-screen w-screen overflow-hidden text-ink">
      <a href="#main" className="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-[100] focus:rounded-ctl focus:bg-raised focus:px-3 focus:py-2">
        跳到主要内容
      </a>
      <aside className={cx("material-chrome grain flex shrink-0 flex-col transition-[width] duration-300 ease-[var(--ease-soft)]", collapsed ? "w-[64px]" : "w-[232px]")}>
        <div className={cx("relative z-[2] flex h-14 items-center gap-2.5", collapsed ? "justify-center" : "px-5")}>
          <span className="grid size-8 shrink-0 place-items-center rounded-sm bg-[linear-gradient(160deg,color-mix(in_srgb,var(--c-accent)_70%,var(--color-on-accent)),var(--c-accent))] text-on-accent shadow-btn">
            <Sprout className="size-[18px]" />
          </span>
          {!collapsed && (
            <span className="min-w-0 leading-tight">
              <span className="block truncate text-callout font-semibold tracking-[-0.01em]">星露谷模组管家</span>
              <span className="num block text-caption text-ink-3">v{health?.version ?? APP_VERSION}</span>
            </span>
          )}
        </div>
        <nav aria-label="主导航" className={cx("scroll-thin relative z-[2] flex-1 space-y-0.5 overflow-y-auto pt-2", collapsed ? "px-2" : "px-3")}>
          {main.map((it, i) => navBtn(it, i + 1))}
          {collapsed ? <div className="mx-3 my-3 h-px bg-sep" /> : <p className="px-3 pt-5 pb-1.5 text-caption font-medium text-ink-3">进阶</p>}
          {more.map((it, i) => navBtn(it, i + main.length + 1))}
        </nav>
        <div className={cx("relative z-[2] space-y-2.5 pb-3", collapsed ? "px-2" : "px-4")}>
          {!collapsed && (
            <>
              <div className="flex rounded-sm bg-fill-2 p-[3px]" role="radiogroup" aria-label="深浅色">
                {modes.map((m) => (
                  <button
                    key={m.v}
                    type="button"
                    role="radio"
                    aria-checked={ap.mode === m.v}
                    aria-label={m.label}
                    title={m.label}
                    onClick={() => setAppearance({ mode: m.v })}
                    className={cx("flex h-6 flex-1 items-center justify-center rounded-xs transition-colors", ap.mode === m.v ? "bg-thumb text-ink shadow-card" : "text-ink-3 hover:text-ink")}
                  >
                    {m.icon}
                  </button>
                ))}
              </div>
            </>
          )}
          {(() => {
            const toggle = (
              <button
                type="button"
                aria-label={collapsed ? "展开导航" : "收起导航"}
                onClick={() => setCollapsed(!collapsed)}
                className={cx("flex h-8 w-full items-center gap-2 rounded-sm text-footnote text-ink-3 hover:bg-fill hover:text-ink", collapsed ? "justify-center" : "px-2")}
              >
                {collapsed ? <PanelLeftOpen className="size-4" /> : <PanelLeftClose className="size-4" />}
                {!collapsed && "收起导航"}
              </button>
            );
            return collapsed ? (
              <Tooltip side="right" className="flex w-full" label="展开导航">
                {toggle}
              </Tooltip>
            ) : (
              toggle
            );
          })()}
        </div>
      </aside>
      <div className="flex min-w-0 flex-1 flex-col pt-2 pr-2 pb-2">
        <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-ctl bg-canvas shadow-pane" style={{ ["--bar-h" as string]: "60px" }}>
          <TopBar under={under.value} />
          <main ref={under.ref} id="main" tabIndex={-1} key={view} className="relative flex min-h-0 flex-1 animate-page-in flex-col overflow-hidden outline-none">
            {children}
          </main>
          <StatusStrip />
        </div>
      </div>
    </div>
  );
}

/**
 * 顶栏只在有内容滚到它下面时才变成毛玻璃（Apple 的 scroll-edge 外观）。
 * 没有内容在下面时模糊毫无意义，却会让每一帧都重新计算模糊——列表滚动时尤其浪费。
 */
function useScrolledUnderBar(view: ViewId) {
  const ref = useRef<HTMLElement>(null);
  const [value, setValue] = useState(false);
  useEffect(() => {
    setValue(false);
    const main = ref.current;
    if (!main) return;
    let raf = 0;
    const onScroll = (e: Event) => {
      const t = e.target as HTMLElement;
      if (raf || !(t instanceof HTMLElement)) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const bar = main.getBoundingClientRect().top + 60;
        setValue(t.scrollTop > 2 && t.getBoundingClientRect().top < bar);
      });
    };
    main.addEventListener("scroll", onScroll, { capture: true, passive: true });
    return () => {
      main.removeEventListener("scroll", onScroll, { capture: true });
      cancelAnimationFrame(raf);
    };
  }, [view]);
  return { ref, value };
}

function TopBar({ under }: { under: boolean }) {
  const { navigate, profiles, view, overview, bump, setLastScanMs, settings } = useApp();
  const toast = useToast();
  const L = useLaunch();
  const active = profiles.find((p) => p.is_active);
  const running = L.playing;
  const [profileOpen, setProfileOpen] = useState(false);
  const [launchOpen, setLaunchOpen] = useState(false);
  const [switchTarget, setSwitchTarget] = useState<ModProfile | null>(null);
  const [checking, setChecking] = useState(false);
  const c = overview?.counts;
  const upd = c ? updatableCount(c) : 0;
  const problems = c ? c.missing_deps_count + c.smapi_error_count : 0;

  const checkUpdates = async () => {
    setChecking(true);
    try {
      const r = await api.scanMods({ check_remote: true, check_paired_translations: true, check_smapi: true });
      setLastScanMs(r.scan_ms);
      const cc = r.overview.counts;
      const n = updatableCount(cc);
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
    <header
      data-under={under || undefined}
      className={cx("absolute inset-x-0 top-0 z-30 flex h-[var(--bar-h)] items-center gap-2 px-6 transition-[background-color,box-shadow] duration-200", under ? "material-bar shadow-hairline" : "bg-transparent")}
    >
      <button
        type="button"
        onClick={() => setUi({ palette: true })}
        className="flex h-8 w-full max-w-[360px] min-w-[160px] items-center gap-2 rounded-sm bg-fill-2 px-3 text-left text-footnote text-ink-3 transition-colors hover:bg-fill-3"
        aria-label="搜索模组或功能（Ctrl+K）"
      >
        <Search className="size-4 shrink-0" />
        <span className="flex-1 truncate">搜索模组、找功能</span>
        <span className="hidden items-center gap-0.5 md:flex">
          <Kbd>Ctrl</Kbd>
          <Kbd>K</Kbd>
        </span>
      </button>
      <div className="flex-1" />
      <Button size="sm" variant="ghost" aria-label={checking ? "正在检查更新" : `检查更新${upd > 0 ? `（${upd} 个有新版本）` : ""}`} onClick={checkUpdates} disabled={checking} icon={checking ? <LoaderCircle className="size-4 animate-spin" /> : <CircleArrowDown className="size-4" />} title="查询所有模组、汉化和 SMAPI 有没有新版本">
        <span className="max-[1180px]:hidden">{checking ? "正在检查…" : "检查更新"}</span>
        {upd > 0 && !checking && <span className="num text-caption text-accent-ink">{upd}</span>}
      </Button>
      <div className="relative">
        <Button
          size="sm"
          variant="ghost"
          onClick={() => setProfileOpen((v) => !v)}
          aria-expanded={profileOpen}
          aria-haspopup="menu"
          className="max-w-[220px]"
          title="当前玩法方案：点击切换"
          iconRight={<ChevronDown className="size-3.5 text-ink-3" />}
        >
          <span className="size-2 shrink-0 rounded-full" style={{ background: active?.color ?? "var(--c-ink-4)" }} />
          <span className="min-w-0 truncate max-[1180px]:max-w-[90px]">{active?.name ?? "未选方案"}</span>
        </Button>
        <Popover open={profileOpen} onClose={() => setProfileOpen(false)} anchorClass="right-0 top-full mt-2" className="w-[320px]">
          <p className="px-4 pt-3 text-caption text-ink-3">切换前会先告诉你哪些模组会变化</p>
          <Menu label="玩法方案">
            {profiles.map((p) => (
              <MenuItem
                key={p.id}
                selected={p.is_active}
                icon={<span className="mt-1 block size-2 rounded-full" style={{ background: p.color }} />}
                hint={p.bound_save_folder ? `绑定存档 ${p.bound_save_folder.split("_")[0]}` : p.description || "未绑定存档"}
                onClick={() => {
                  setProfileOpen(false);
                  if (!p.is_active) setSwitchTarget(p);
                }}
              >
                {p.name}
              </MenuItem>
            ))}
            <MenuSeparator />
            <MenuItem icon={<Settings2 />} onClick={() => (setProfileOpen(false), navigate("profiles", { tab: "profiles" }))}>
              管理方案与存档绑定
            </MenuItem>
            <MenuItem icon={<Wand2 />} onClick={() => (setProfileOpen(false), navigate("profiles", { tab: "wizard" }))}>
              为新存档建一套方案
            </MenuItem>
          </Menu>
        </Popover>
      </div>
      {view !== "overview" &&
        (running ? (
          <Button size="sm" variant="tinted" onClick={() => L.launch.errors > 0 && navigate("diagnostics", { tab: "log" })} className="rounded-full">
            <span className={cx("size-1.5 rounded-full", L.launch.phase === "timeout" ? "bg-warning" : "bg-accent", (L.launch.phase === "starting" || L.launch.phase === "loading") && "animate-pulse")} />
            {L.launch.phase === "ready" ? "游戏进行中" : L.launch.phase === "starting" ? "正在启动…" : L.launch.phase === "loading" ? `加载中 ${L.pct}%` : L.launch.phase === "timeout" ? "加载超时" : "游戏运行中"}
            {L.launch.phase === "ready" && L.launch.errors > 0 && <span className="num text-danger">{L.launch.errors} 处报错</span>}
          </Button>
        ) : (
          <div className="relative ml-1 flex">
            <button
              type="button"
              onClick={L.start}
              disabled={L.launching || L.gameRunning}
              className="press relative flex h-8 items-center gap-1.5 rounded-l-full bg-accent pr-2.5 pl-3.5 text-footnote font-medium text-on-accent transition-colors hover:bg-accent-hover disabled:opacity-50"
              title={`开始游戏 · 加载 ${L.enabled} 个模组`}
            >
              {L.launching ? <LoaderCircle className="size-3.5 animate-spin" /> : <Play className="size-3.5 fill-current" />}
              开始游戏
              {problems > 0 && <span className="absolute -top-0.5 right-0 size-2 rounded-full bg-danger ring-2 ring-canvas" aria-label={`${problems} 个问题`} />}
            </button>
            <button
              type="button"
              aria-label="开始游戏的选项"
              aria-expanded={launchOpen}
              onClick={() => setLaunchOpen((v) => !v)}
              className="press flex h-8 items-center rounded-r-full bg-accent pr-2.5 pl-1.5 text-on-accent shadow-split transition-colors hover:bg-accent-hover"
            >
              <ChevronDown className="size-3.5" />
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

export function LaunchOptions({ L, problems, args, bound, onFix }: { L: ReturnType<typeof useLaunch>; problems: number; args?: string; bound: string | null; onFix: () => void }) {
  return (
    <div className="space-y-3 p-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-callout font-medium">开玩前自动备份存档</p>
          <p className="mt-0.5 text-footnote text-ink-3">{bound ? `会备份「${bound.split("_")[0]}」这个存档` : "当前方案没有绑定存档，不会备份"}</p>
        </div>
        <Switch checked={L.backupOn} onChange={L.setBackupPref} label="开玩前自动备份存档" />
      </div>
      <div className="h-px bg-sep" />
      <div className="text-footnote text-ink-2">
        <p>
          这次会加载 <b className="num font-semibold text-ink">{formatNumber(L.enabled)}</b> 个模组
        </p>
        {problems > 0 && (
          <button type="button" className="mt-1 font-medium text-danger hover:underline" onClick={onFix}>
            有 {problems} 个模组可能不工作，开玩前先看看
          </button>
        )}
        {args && (
          <details className="mt-1 text-caption text-ink-3">
            <summary className="cursor-pointer">高级：启动参数</summary>
            <code className="mono">{args}</code>
          </details>
        )}
      </div>
    </div>
  );
}
