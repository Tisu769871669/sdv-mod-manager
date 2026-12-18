import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { AppEvent, GameExitVerdict, HealthStatus, ModProfile, NpcLookCleanedChoice, OverviewResponse, SettingsPublic } from "./ipc-types";
import { api, isTauriRuntime, subscribeAppEvents } from "./tauri-bridge";
import { useToast } from "../components/overlays";
import { EVENT_LABEL } from "./labels";
import { lookCleanedNames } from "./npc-look-words";

export type ViewId = "overview" | "library" | "search" | "diagnostics" | "updates" | "workshop" | "profiles" | "history" | "settings" | "npcs";

export type LibraryBucket = "all" | "enabled" | "disabled" | "updatable" | "issues" | "direct_cn" | "compat_problem" | "compat_unofficial" | "adds_to_save";

export interface NavIntent {
  tab?: string;
  category?: string | null;
  bucket?: LibraryBucket;
  tag?: string | null;
  search?: string;
  suiteKey?: string;
}

export type DrawerTab = "guide" | "preview" | "config" | "components" | "deps" | "pairing" | "log";

export interface ActiveTask {
  key: string;
  type: AppEvent["event_type"];
  label: string;
  message: string;
  current: number;
  total: number;
  done: boolean;
  updatedAt: number;
}

export interface LaunchState {
  /** V1.6 Q：timeout = 后端 600 秒还没等到标题画面，已停止计时（游戏可能还开着） */
  phase: "idle" | "starting" | "loading" | "ready" | "timeout" | "exited";
  message: string;
  current: number;
  total: number;
  errors: number;
  warnings: number;
  /** V1.6 Q：当前加载到哪一步（后端给的大白话，如「内容补丁正在解析 273 个内容包…」） */
  subPhaseZh?: string | null;
  /** V1.6 Q：按后端 elapsed_ms 推出的「点开始游戏的时刻」（本机毫秒时间戳），用来显示已用秒数 */
  startedAt?: number | null;
  /** V1.6 Q：真正到标题画面用了多久（毫秒） */
  titleReadyMs?: number | null;
  /** V1.6 Q：这次启动写进启动历史的记录 ID */
  bootRunId?: string | null;
}

interface AppCtx {
  view: ViewId;
  intent: (NavIntent & { view: ViewId; nonce: number }) | null;
  navigate: (view: ViewId, intent?: NavIntent) => void;

  health: HealthStatus | null;
  overview: OverviewResponse | null;
  profiles: ModProfile[];
  settings: SettingsPublic | null;
  setSettings: (s: SettingsPublic) => void;
  coreError: unknown;
  refreshCore: () => Promise<void>;

  /** 数据版本号：任何写操作成功后 +1，页面据此刷新 */
  version: number;
  bump: () => void;
  logVersion: number;
  refreshLogStats: () => Promise<void>;

  drawerSuite: string | null;
  /** 打开详情抽屉；可选直接定位到某个页签（如 "config" 模组配置） */
  openSuite: (suiteKey: string, tab?: DrawerTab) => void;
  /** 最近一次「打开到指定页签」的意图（nonce 保证同一 Mod 重复跳转也会生效） */
  drawerTabIntent: { tab: DrawerTab; nonce: number } | null;
  closeSuite: () => void;

  tasks: ActiveTask[];
  lastEvent: AppEvent | null;
  gameRunning: boolean;
  launch: LaunchState;
  setLaunch: (l: Partial<LaunchState>) => void;
  lastScanMs: number | null;
  setLastScanMs: (ms: number) => void;
  railCollapsed: boolean;
  setRailCollapsed: (v: boolean) => void;
  isNative: boolean;
  /** V1.4：最近一次游戏退出的判断（正常 / 闪退 / 说不准） */
  lastExit: GameExitVerdict | null;
  /** 闪退提示弹窗要展示的那次退出（关掉后为空） */
  crashNotice: GameExitVerdict | null;
  dismissCrashNotice: () => void;
  /** NPC 外观：选择或 looks.json 变了就 +1（npc_looks_updated 事件、在图鉴里换装后） */
  lookVersion: number;
  bumpLooks: () => void;
  /** V1.6 R：进存档保护数据变了（收到 save_guard_updated）就 +1 */
  guardVersion: number;
  /** 最近一次因为模组被停用 / 删除而失效、回退到默认的外观选择（关掉后为空） */
  lookCleaned: NpcLookCleanedChoice[];
  dismissLookCleaned: () => void;
}

const Ctx = createContext<AppCtx | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const toast = useToast();
  const [view, setView] = useState<ViewId>("overview");
  const [intent, setIntent] = useState<AppCtx["intent"]>(null);
  const nonce = useRef(0);
  const [health, setHealth] = useState<HealthStatus | null>(null);
  const [overview, setOverview] = useState<OverviewResponse | null>(null);
  const [profiles, setProfiles] = useState<ModProfile[]>([]);
  const [settings, setSettings] = useState<SettingsPublic | null>(null);
  const [coreError, setCoreError] = useState<unknown>(null);
  const [version, setVersion] = useState(0);
  const [logVersion, setLogVersion] = useState(0);
  const [drawerSuite, setDrawerSuite] = useState<string | null>(null);
  const [drawerTabIntent, setDrawerTabIntent] = useState<AppCtx["drawerTabIntent"]>(null);
  const drawerNonce = useRef(0);
  const openSuite = useCallback((suiteKey: string, tab?: DrawerTab) => {
    drawerNonce.current += 1;
    setDrawerTabIntent(tab ? { tab, nonce: drawerNonce.current } : null);
    setDrawerSuite(suiteKey);
  }, []);
  const [tasks, setTasks] = useState<ActiveTask[]>([]);
  const [lastEvent, setLastEvent] = useState<AppEvent | null>(null);
  const [gameRunning, setGameRunning] = useState(false);
  const [launch, setLaunchState] = useState<LaunchState>({ phase: "idle", message: "", current: 0, total: 0, errors: 0, warnings: 0 });
  const [lastScanMs, setLastScanMs] = useState<number | null>(null);
  const [lastExit, setLastExit] = useState<GameExitVerdict | null>(null);
  const [crashNotice, setCrashNotice] = useState<GameExitVerdict | null>(null);
  const [lookVersion, setLookVersion] = useState(0);
  const [guardVersion, setGuardVersion] = useState(0);
  const [lookCleaned, setLookCleaned] = useState<NpcLookCleanedChoice[]>([]);
  const bumpLooks = useCallback(() => setLookVersion((v) => v + 1), []);
  // 窄窗口（< 1200px）默认收起导航栏，给高密度列表让出空间
  const [railCollapsed, setRailCollapsed] = useState(() => typeof window !== "undefined" && window.innerWidth < 1200);

  const navigate = useCallback((v: ViewId, i?: NavIntent) => {
    setView(v);
    nonce.current += 1;
    setIntent(i ? { ...i, view: v, nonce: nonce.current } : null);
  }, []);

  const refreshCore = useCallback(async () => {
    try {
      const [h, o, p] = await Promise.all([api.getHealth(), api.getOverview(), api.listProfiles()]);
      setHealth(h);
      setOverview(o);
      setProfiles(p);
      setGameRunning(h.game_running || o.game_running);
      setLastScanMs((prev) => prev ?? o.last_scan_ms);
      setCoreError(null);
    } catch (e) {
      setCoreError(e);
    }
  }, []);

  useEffect(() => {
    void refreshCore();
    api.getSettings().then(setSettings).catch(() => undefined);
  }, [refreshCore]);

  const bump = useCallback(() => {
    setVersion((v) => v + 1);
    void refreshCore();
  }, [refreshCore]);

  // 日志解析本身依赖 version，单独通知套件列表和详情，避免循环解析。
  const refreshLogStats = useCallback(async () => {
    setOverview(await api.getOverview());
    setLogVersion((v) => v + 1);
  }, []);

  const bumpRef = useRef(bump);
  bumpRef.current = bump;
  const toastRef = useRef(toast);
  toastRef.current = toast;
  const navRef = useRef(navigate);
  const viewRef = useRef(view);
  viewRef.current = view;
  navRef.current = navigate;

  // ── 全局实时事件订阅（app_event） ──
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let disposed = false;
    const timers = new Set<number>();
    // 兜底：30 秒未更新的进度任务自动移除，避免后端漏发完成事件导致常驻转圈
    const sweep = window.setInterval(() => {
      const now = Date.now();
      setTasks((ts) => (ts.some((t) => now - t.updatedAt > 30_000) ? ts.filter((t) => now - t.updatedAt <= 30_000) : ts));
    }, 5000);
    subscribeAppEvents((ev) => {
      setLastEvent(ev);
      const key = ev.job_id ?? ev.event_type;
      // total = 0 表示无可度量进度：通知型事件视为已完成，其余视为不确定进度（由下方过期清理兜底）
      const done =
        ev.total > 0
          ? ev.current >= ev.total
          : ["staging_updated", "game_status_changed", "nxm_received", "profile_switched"].includes(ev.event_type);
      // 管家自更新的进度由底部状态条的新版本胶囊单独显示（src/components/AppUpdate.tsx），不进通用任务列表
      if (ev.event_type !== "game_status_changed" && ev.event_type !== "smapi_launch_update" && ev.event_type !== "app_update_progress") {
        setTasks((ts) => {
          const rest = ts.filter((t) => t.key !== key);
          return [
            ...rest,
            { key, type: ev.event_type, label: EVENT_LABEL[ev.event_type], message: ev.message, current: ev.current, total: ev.total, done, updatedAt: Date.now() },
          ];
        });
        if (done) {
          const t = window.setTimeout(() => {
            setTasks((ts) => ts.filter((x) => !(x.key === key && x.done)));
            timers.delete(t);
          }, 2600);
          timers.add(t);
        }
      }
      switch (ev.event_type) {
        case "staging_updated":
          // 已经在「更新与安装」页时列表会自己刷新，不再额外弹提示
          if (viewRef.current !== "updates")
            toastRef.current.push({
              tone: "accent",
              title: "有新的压缩包下载好了",
              message: "在「更新与安装」里确认一下就能装",
              action: { label: "去看看", onClick: () => navRef.current("updates", { tab: "staging" }) },
            });
          bumpRef.current();
          break;
        case "nxm_received":
          toastRef.current.info("收到 nxm:// 下载请求", ev.message);
          break;
        case "game_status_changed": {
          const d = (ev.data && typeof ev.data === "object" ? ev.data : {}) as { running?: boolean; game_running?: boolean; exit?: GameExitVerdict };
          const running = !!(d.running ?? d.game_running);
          setGameRunning(running);
          // V1.5 F5-1：一退出就把首页加载卡片复位（进度归零），不再残留「正在加载模组 100%」
          if (!running) setLaunchState({ phase: "exited", message: ev.message, current: 0, total: 0, errors: 0, warnings: 0 });
          else setLaunchState((l) => (l.phase === "exited" || l.phase === "idle" ? { ...l, phase: "loading", current: 0, total: 0, subPhaseZh: null, startedAt: l.phase === "idle" ? (l.startedAt ?? Date.now()) : Date.now(), titleReadyMs: null, bootRunId: null } : l));
          // V1.5 F3：这次玩的存档绑定了别的方案 → 不在首页时弹一条提醒（首页有提醒条）
          if (!running && d.exit?.save_profile_mismatch && viewRef.current !== "overview") {
            const m = d.exit.save_profile_mismatch;
            toastRef.current.push({
              tone: "warning",
              title: "存档和玩法方案对不上",
              message: m.message_zh,
              duration: 12000,
              action: { label: "去首页处理", onClick: () => navRef.current("overview") },
            });
          }
          if (!running && d.exit) {
            const exit = d.exit;
            setLastExit(exit);
            // 闪退排查进行中：每轮结束提醒回去选结果；否则闪退时弹出提示
            api
              .bisectStatus()
              .then((b) => {
                if (b?.status === "testing") {
                  // 已经在问题修复页时页面会自己刷新，不再弹提示
                  if (viewRef.current === "diagnostics") return;
                  toastRef.current.push({
                    tone: exit.kind === "crash" ? "warning" : "accent",
                    title: `这一轮结束了：${exit.title_zh}`,
                    message: "回到闪退排查，确认这一轮的结果",
                    action: { label: "回到排查", onClick: () => navRef.current("diagnostics", { tab: "crash" }) },
                  });
                } else if (exit.kind === "crash") setCrashNotice(exit);
              })
              .catch(() => {
                if (exit.kind === "crash") setCrashNotice(exit);
              });
          }
          bumpRef.current();
          break;
        }
        case "smapi_launch_update": {
          const d = (ev.data ?? {}) as { phase?: string; errors?: number; warnings?: number; sub_phase_zh?: string | null; elapsed_ms?: number | null; title_ready_ms?: number | null; boot_run_id?: string | null };
          const phase = d.phase === "ready" ? "ready" : d.phase === "exited" ? "exited" : d.phase === "timeout" ? "timeout" : "loading";
          if (phase === "exited") {
            setGameRunning(false);
            setLaunchState((l) => ({ ...l, phase, message: ev.message, current: 0, total: 0 }));
            break;
          }
          setLaunchState((l) => ({
            phase,
            message: ev.message,
            current: ev.current,
            total: ev.total,
            errors: d.errors ?? l.errors,
            warnings: d.warnings ?? l.warnings,
            subPhaseZh: d.sub_phase_zh ?? (phase === "loading" ? l.subPhaseZh : null),
            startedAt: typeof d.elapsed_ms === "number" ? Date.now() - d.elapsed_ms : l.startedAt,
            titleReadyMs: d.title_ready_ms ?? (phase === "ready" ? l.titleReadyMs : null),
            bootRunId: d.boot_run_id ?? l.bootRunId ?? null,
          }));
          if (phase === "ready") toastRef.current.success("游戏已到标题画面", ev.message);
          break;
        }
        case "profile_switched":
          if (done) bumpRef.current();
          break;
        case "save_guard_updated":
          setGuardVersion((v) => v + 1);
          break;
        case "npc_looks_updated": {
          setLookVersion((v) => v + 1);
          setGuardVersion((v) => v + 1);
          const d = (ev.data && typeof ev.data === "object" ? ev.data : {}) as { cleaned_choices?: NpcLookCleanedChoice[] };
          const cleaned = Array.isArray(d.cleaned_choices) ? d.cleaned_choices : [];
          if (cleaned.length) {
            setLookCleaned(cleaned);
            // 在角色图鉴里会有一条提示条，不再额外弹
            if (viewRef.current !== "npcs") {
              const names = lookCleanedNames(cleaned);
              toastRef.current.push({
                tone: "warning",
                title: `${names.length} 位角色的外观回到了默认`,
                message: `选的那一套所在的模组被停用或删除了：${names.slice(0, 4).join("、")}${names.length > 4 ? ` 等` : ""}`,
                action: { label: "去角色图鉴看看", onClick: () => navRef.current("npcs") },
              });
            }
          }
          break;
        }
        default:
          break;
      }
    })
      .then((u) => {
        if (disposed) u();
        else unlisten = u;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
      timers.forEach((t) => window.clearTimeout(t));
      window.clearInterval(sweep);
    };
  }, []);

  const setLaunch = useCallback((l: Partial<LaunchState>) => setLaunchState((prev) => ({ ...prev, ...l })), []);
  const dismissCrashNotice = useCallback(() => setCrashNotice(null), []);
  const dismissLookCleaned = useCallback(() => setLookCleaned([]), []);

  // 管家重启后：有没结束的闪退排查就提醒一下（排查状态存在数据库里，可以接着做或一键恢复）
  useEffect(() => {
    api
      .bisectStatus()
      .then((b) => {
        if (b)
          toastRef.current.push({
            tone: "accent",
            title: b.status === "testing" ? `闪退排查进行到第 ${b.round_number} 轮` : "闪退排查已经有结果了",
            message: "模组的启用状态还是排查中的样子，可以接着做，也可以一键恢复原样",
            action: { label: "去看看", onClick: () => navRef.current("diagnostics", { tab: "crash" }) },
          });
      })
      .catch(() => undefined);
    api
      .getLastGameExit()
      .then((v) => v && setLastExit(v))
      .catch(() => undefined);
  }, []);

  const value = useMemo<AppCtx>(
    () => ({
      view,
      intent,
      navigate,
      health,
      overview,
      profiles,
      settings,
      setSettings,
      coreError,
      refreshCore,
      version,
      bump,
      logVersion,
      refreshLogStats,
      drawerSuite,
      openSuite,
      drawerTabIntent,
      closeSuite: () => setDrawerSuite(null),
      tasks,
      lastEvent,
      gameRunning,
      launch,
      setLaunch,
      lastScanMs,
      setLastScanMs,
      railCollapsed,
      setRailCollapsed,
      isNative: isTauriRuntime(),
      lastExit,
      crashNotice,
      dismissCrashNotice,
      lookVersion,
      bumpLooks,
      guardVersion,
      lookCleaned,
      dismissLookCleaned,
    }),
    [view, intent, navigate, health, overview, profiles, settings, coreError, refreshCore, version, bump, logVersion, refreshLogStats, drawerSuite, openSuite, drawerTabIntent, tasks, lastEvent, gameRunning, launch, setLaunch, lastScanMs, railCollapsed, lastExit, crashNotice, dismissCrashNotice, lookVersion, bumpLooks, guardVersion, lookCleaned, dismissLookCleaned],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useApp(): AppCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("useApp must be used inside AppProvider");
  return c;
}

/** 当导航意图指向当前视图时触发（含首次挂载）。 */
export function useIntent(view: ViewId, handler: (i: NavIntent) => void) {
  const { intent } = useApp();
  const h = useRef(handler);
  h.current = handler;
  const seen = useRef<number | null>(null);
  useEffect(() => {
    if (intent && intent.view === view && seen.current !== intent.nonce) {
      seen.current = intent.nonce;
      h.current(intent);
    }
  }, [intent, view]);
}
