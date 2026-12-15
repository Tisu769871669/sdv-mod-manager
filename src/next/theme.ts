// 外观偏好：深浅色（跟随系统或手动）/ 季节主题。持久化到 localStorage，并同步到 <html> data-* 属性。
import { useEffect, useState, useSyncExternalStore } from "react";
import { isTauriRuntime } from "../lib/tauri-bridge";

export type ModePref = "system" | "light" | "dark";
export type Season = "spring" | "summer" | "autumn" | "winter";
export type SeasonPref = Season | "auto";

/** 中文字体：内置思源黑体（默认）或系统微软雅黑 */
export type CjkFont = "bundled" | "system";

export interface Appearance {
  mode: ModePref;
  season: SeasonPref;
  cjkFont: CjkFont;
}

const KEY = "sdv.appearance.v1";
const DEFAULTS: Appearance = { mode: "system", season: "auto", cjkFont: "bundled" };

function read(): Appearance {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { ...DEFAULTS, ...(JSON.parse(raw) as Partial<Appearance>) };
  } catch {
    /* ignore */
  }
  return DEFAULTS;
}

let state: Appearance = typeof window === "undefined" ? DEFAULTS : read();
const subs = new Set<() => void>();
const mql = typeof window !== "undefined" ? window.matchMedia("(prefers-color-scheme: dark)") : null;

export function seasonForDate(d = new Date()): Season {
  const m = d.getMonth() + 1;
  return m >= 3 && m <= 5 ? "spring" : m >= 6 && m <= 8 ? "summer" : m >= 9 && m <= 11 ? "autumn" : "winter";
}

export function resolvedMode(a: Appearance = state): "light" | "dark" {
  if (a.mode === "system") return mql?.matches ? "dark" : "light";
  return a.mode;
}

export function resolvedSeason(a: Appearance = state): Season {
  return a.season === "auto" ? seasonForDate() : a.season;
}

function apply() {
  const el = document.documentElement;
  el.dataset.mode = resolvedMode();
  el.dataset.season = resolvedSeason();
  if (state.cjkFont === "system") el.dataset.cjk = "system";
  else delete el.dataset.cjk;
  const meta = document.querySelector('meta[name="color-scheme"]');
  meta?.setAttribute("content", resolvedMode());
  void syncWindowTheme();
}

/** 应用内切换深浅色时同步原生窗口主题，让 Win11 Mica 色调跟着变（仅 Tauri 运行时） */
async function syncWindowTheme() {
  if (!isTauriRuntime()) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setTheme(state.mode === "system" ? null : state.mode);
  } catch {
    /* 权限缺失或平台不支持时忽略 */
  }
}

/**
 * Win11 Mica：前端默认不透明背景；只有确认是 Windows 11（platformVersion 主版本 ≥ 13）才切到透出 Mica 的样式。
 * 开发环境可用 ?mica=sim 查看「模拟 Mica」效果（服务器截图用）。
 */
export async function detectMica() {
  const el = document.documentElement;
  if (import.meta.env.DEV && new URLSearchParams(location.search).get("mica") === "sim") {
    el.dataset.mica = "sim";
    return;
  }
  if (!isTauriRuntime()) return;
  try {
    const uad = (navigator as Navigator & { userAgentData?: { platform?: string; getHighEntropyValues?: (h: string[]) => Promise<{ platform?: string; platformVersion?: string }> } }).userAgentData;
    if (!uad?.getHighEntropyValues) return;
    const v = await uad.getHighEntropyValues(["platformVersion"]);
    const major = Number((v.platformVersion ?? "").split(".")[0]);
    if ((v.platform ?? uad.platform) === "Windows" && major >= 13) el.dataset.mica = "win11";
  } catch {
    /* 拿不到就按不支持处理 */
  }
}

export function setAppearance(patch: Partial<Appearance>) {
  state = { ...state, ...patch };
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    /* ignore */
  }
  apply();
  subs.forEach((f) => f());
}

export function initAppearance(overrides?: Partial<Appearance>) {
  if (overrides) state = { ...state, ...overrides };
  apply();
  void detectMica();
  mql?.addEventListener("change", () => {
    apply();
    subs.forEach((f) => f());
  });
}

let snapshotKey = "";
let snapshot = { ...state, resolvedMode: resolvedMode(), resolvedSeason: resolvedSeason() };
function getSnapshot() {
  const k = `${state.mode}|${state.season}|${state.cjkFont}|${resolvedMode()}|${resolvedSeason()}`;
  if (k !== snapshotKey) {
    snapshotKey = k;
    snapshot = { ...state, resolvedMode: resolvedMode(), resolvedSeason: resolvedSeason() };
  }
  return snapshot;
}

export function useAppearance() {
  return useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    getSnapshot,
  );
}

/** 尊重系统「减少动态效果」 */
export function usePrefersReducedMotion(): boolean {
  const q = typeof window !== "undefined" ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;
  const v = useSyncExternalStore(
    (cb) => {
      q?.addEventListener("change", cb);
      return () => q?.removeEventListener("change", cb);
    },
    () => !!q?.matches,
  );
  return v;
}

/** 当前北京时间的小时（玩家在国内，全应用统一按北京时间显示） */
export function beijingHour(d = new Date()): number {
  return Number(new Intl.DateTimeFormat("en-US", { hour: "numeric", hourCycle: "h23", timeZone: "Asia/Shanghai" }).format(d));
}

export type DayPhase = "dawn" | "day" | "dusk" | "night";
export function dayPhase(h = beijingHour()): DayPhase {
  return h >= 5 && h < 8 ? "dawn" : h >= 8 && h < 17 ? "day" : h >= 17 && h < 19 ? "dusk" : "night";
}

export function greeting(h = beijingHour()): string {
  return h < 5 ? "夜深了" : h < 11 ? "早上好" : h < 13 ? "中午好" : h < 18 ? "下午好" : "晚上好";
}

/** 首页渐变流动动画是否应运行：窗口可见且聚焦、游戏没在运行、没开「减少动态效果」 */
export function useAmbientMotion(gameRunning: boolean): boolean {
  const reduced = usePrefersReducedMotion();
  const [active, setActive] = useState(() => !document.hidden && document.hasFocus());
  useEffect(() => {
    const upd = () => setActive(!document.hidden && document.hasFocus());
    document.addEventListener("visibilitychange", upd);
    window.addEventListener("focus", upd);
    window.addEventListener("blur", upd);
    return () => {
      document.removeEventListener("visibilitychange", upd);
      window.removeEventListener("focus", upd);
      window.removeEventListener("blur", upd);
    };
  }, []);
  return active && !reduced && !gameRunning;
}
