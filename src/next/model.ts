// 新界面共享数据模型：首页「能不能玩 + 待办」、全量模组列表、启动游戏。
import { useCallback, useMemo, useState } from "react";
import type { LaunchState } from "../lib/app-context";
import { useSaveSafety } from "../components/SaveSafety";
import type { ModSuite } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp, type ViewId, type NavIntent } from "../lib/app-context";
import { useAsync } from "../lib/hooks";
import { matchSuite } from "./search";

export type TodoKind = "fix" | "update" | "install" | "tip";

export interface Todo {
  id: string;
  kind: TodoKind;
  count: number;
  title: string;
  detail: string;
  action: string;
  go: [ViewId, NavIntent?];
  /** 外部链接（如 SMAPI 下载页），优先于 go */
  url?: string | null;
}

export type PlayStatus = "loading" | "ready" | "attention" | "blocked";

export function useHomeModel() {
  const { overview: o, profiles, gameRunning, health } = useApp();
  return useMemo(() => {
    if (!o) return { status: "loading" as PlayStatus, todos: [] as Todo[], fixCount: 0, blockers: [] as string[], o: null, active: null, health };
    const c = o.counts;
    const todos: Todo[] = [];
    const blockers: string[] = [];
    if (!o.smapi_installed_version) blockers.push("还没装 SMAPI（Mod 加载器）");
    if (!o.game_version) blockers.push("没找到星露谷游戏目录");
    if (c.missing_deps_count > 0)
      todos.push({
        id: "deps", kind: "fix", count: c.missing_deps_count,
        title: `${c.missing_deps_count} 个模组缺少前置`,
        detail: "缺少它们依赖的模组，进游戏后不会生效",
        action: "一键修复", go: ["diagnostics", { tab: "deps" }],
      });
    if (c.smapi_error_count > 0)
      todos.push({
        id: "errors", kind: "fix", count: c.smapi_error_count,
        title: `上次游戏有 ${c.smapi_error_count} 处报错`,
        detail: "已帮你翻译成中文并标出是哪个模组",
        action: "看看怎么修", go: ["diagnostics", { tab: "log" }],
      });
    if (c.duplicate_ids_count > 0)
      todos.push({
        id: "dup", kind: "fix", count: c.duplicate_ids_count,
        title: `${c.duplicate_ids_count} 个模组装重复了`,
        detail: "同一个模组有两份，游戏只会加载其中一份",
        action: "去处理", go: ["diagnostics", { tab: "deps" }],
      });
    if (blockers.length)
      todos.unshift({
        id: "blocked", kind: "fix", count: blockers.length,
        title: blockers.join("；"),
        detail: "先在设置里确认游戏文件夹，或安装 SMAPI",
        action: "去设置", go: ["settings"],
      });
    if (c.compat_broken_count > 0)
      todos.push({
        id: "compat_broken", kind: "fix", count: c.compat_broken_count,
        title: `${c.compat_broken_count} 个模组已损坏或停更`,
        detail: c.compat_unofficial_count > 0 ? `官方兼容列表说它们不能用了；另有 ${c.compat_unofficial_count} 个有非官方修复版` : "官方兼容列表说它们在当前游戏里不能用了",
        action: "看看是哪些", go: ["library", { bucket: "compat_problem" }],
      });
    if (c.compat_unofficial_count > 0)
      todos.push({
        id: "compat_unofficial", kind: "tip", count: c.compat_unofficial_count,
        title: `${c.compat_unofficial_count} 个模组有非官方修复版`,
        detail: "作者没更新，但有网友做了能用的修复版",
        action: "看看是哪些", go: ["library", { bucket: "compat_unofficial" }],
      });
    if (o.stardrop_path_mismatch.detected)
      todos.push({
        id: "drift", kind: "fix", count: 1,
        title: "另一个管理器也在管 Mods 文件夹",
        detail: "Stardrop 用的文件夹和这里不一致，两边同时改容易乱",
        action: "检查路径", go: ["settings"],
      });
    const upd = updatableCount(c);
    if (upd > 0)
      todos.push({
        id: "updates", kind: "update", count: upd,
        title: `${upd} 个模组有新版本`,
        detail: c.translation_lagging > 0 ? `其中 ${c.translation_lagging} 个的汉化还没跟上，会先帮你暂缓` : "本体和汉化会成对更新",
        action: "去更新", go: ["updates", { tab: "queue" }],
      });
    if (o.smapi_update_available)
      todos.push({
        id: "smapi", kind: "update", count: 1,
        title: `SMAPI 可升级到 ${o.smapi_latest_version}`,
        detail: `当前 ${o.smapi_installed_version ?? "未知"}，升级前建议先备份存档`,
        action: "去下载", go: ["overview"], url: o.smapi_update_url,
      });
    if (c.staged_archives > 0)
      todos.push({
        id: "staged", kind: "install", count: c.staged_archives,
        title: `${c.staged_archives} 个下载好的压缩包还没装`,
        detail: "确认一下装到哪个分类，就能一键安装",
        action: "去安装", go: ["updates", { tab: "staging" }],
      });
    if (c.overlay_unpaired > 0)
      todos.push({
        id: "pair", kind: "tip", count: c.overlay_unpaired,
        title: `${c.overlay_unpaired} 个汉化还没认出来源`,
        detail: "认出来以后，本体更新时能自动带上对应汉化",
        action: "自动识别", go: ["workshop", { tab: "pairings" }],
      });
    const fixCount = todos.filter((t) => t.kind === "fix").length;
    const status: PlayStatus = gameRunning ? "ready" : blockers.length ? "blocked" : fixCount > 0 ? "attention" : "ready";
    const active = profiles.find((p) => p.is_active) ?? null;
    return { status, todos, fixCount, blockers, o, active, health };
  }, [o, profiles, gameRunning, health]);
}

/**
 * 统一口径：「可更新」= 有新版本、且没有暂缓的模组数（后端 `active_updatable`）。
 * 侧栏「更新与安装」、顶栏「检查更新」、首页待办、更新页标题都用这一个数。
 */
export function updatableCount(c: { active_updatable?: number; base_updatable: number; translation_only_update: number }) {
  return c.active_updatable ?? c.base_updatable + c.translation_only_update;
}

/** 统一口径：「已启用的模组」= 全部启用 + 部分启用（与列表、首页、启动按钮一致） */
export function enabledSuites(c: { enabled_suites: number; partial_suites: number }) {
  return c.enabled_suites + c.partial_suites;
}

export function useAllSuites() {
  const { version, logVersion } = useApp();
  return useAsync(() => api.listSuites({ sort: "name" }), [version, logVersion]);
}

export type Bucket = "all" | "enabled" | "disabled" | "updatable" | "issues";

export const BUCKET_LABEL: Record<Bucket, string> = {
  all: "全部",
  enabled: "已启用",
  disabled: "已停用",
  updatable: "有更新",
  issues: "有问题",
};

/** 停用口径：已停用，或随父模组停用（V1.5 F5-2：外层父模组停了，SMAPI 实际不会加载它） */
export function isOff(s: ModSuite) {
  return s.enabled_state === "disabled" || !!s.parent_disabled;
}

export function hasIssue(s: ModSuite) {
  // V1.4：「可能直改中文」只是扫描阶段的候选，更新时还会逐文件核对，不算问题
  return s.missing_dep_count > 0 || s.smapi_log_error_count > 0 || !!s.compat?.is_problem;
}
export function hasUpdate(s: ModSuite) {
  return s.has_base_update || s.dual_track_status === "translation_only_update";
}

export function filterSuites(items: ModSuite[], bucket: Bucket, category: string | null, query: string) {
  return items.filter((s) => {
    if (bucket === "enabled" && isOff(s)) return false;
    if (bucket === "disabled" && !isOff(s)) return false;
    if (bucket === "updatable" && !hasUpdate(s)) return false;
    if (bucket === "issues" && !hasIssue(s)) return false;
    if (category && s.category !== category) return false;
    return matchSuite(s, query);
  });
}

export function bucketCounts(items: ModSuite[]): Record<Bucket, number> {
  const r: Record<Bucket, number> = { all: items.length, enabled: 0, disabled: 0, updatable: 0, issues: 0 };
  for (const s of items) {
    if (isOff(s)) r.disabled++;
    else r.enabled++;
    if (hasUpdate(s)) r.updatable++;
    if (hasIssue(s)) r.issues++;
  }
  return r;
}

/** 分类名去掉 [1] 序号前缀，给玩家看 */
export function prettyCategory(c: string) {
  return c.replace(/^\[\d+\]\s*/, "");
}

/**
 * 游戏是否在跑（给首页卡片、顶栏、底栏用）。
 * 直接看 gameRunning：退出事件到达时 app-context 已把它置为 false（后端确认进程清理完才发退出事件）；
 * 不能再用 launch.phase !== "exited" 兜底，否则同一会话里退出后又从 Steam 启动游戏会被误判成没在跑。
 */
export function isPlaying(gameRunning: boolean, launch: Pick<LaunchState, "phase">) {
  return gameRunning || launch.phase === "starting";
}

/** 加载阶段（有进度条、在计时）：只有点了开始游戏后、到标题画面或超时之前才算 */
export function isLoadingPhase(launch: Pick<LaunchState, "phase">) {
  return launch.phase === "starting" || launch.phase === "loading";
}

/** 首页 / 顶栏卡片上的进度文字 */
export function launchLabel(launch: Pick<LaunchState, "phase" | "subPhaseZh">, pct: number) {
  // V1.6 Q：ready 现在等到真正出现标题画面才来；加载中优先显示后端给的「正在做什么」
  if (launch.phase === "loading" && launch.subPhaseZh) return launch.subPhaseZh.replace(/\.{3}$|…$/, "…");
  if (launch.phase === "timeout") return "超过 10 分钟还没到标题画面";
  return launch.phase === "ready" ? "游戏已到标题画面" : launch.phase === "starting" ? "正在启动游戏…" : launch.phase === "loading" ? `正在加载模组 ${pct}%` : "游戏正在运行";
}

/** 开始游戏（含启动前备份存档；版本变化拦截、从存档启动在 SaveSafetyProvider 里） */
export function useLaunch() {
  const { overview, settings, launch, gameRunning } = useApp();
  const { startGame, startFromSave, launching, launchingSave, bisectActive } = useSaveSafety();
  const [backupPref, setBackupPref] = useState<boolean | null>(null);
  const backupOn = backupPref ?? settings?.auto_backup_save_on_launch ?? true;
  const c = overview?.counts;
  const enabled = c ? enabledSuites(c) : 0;
  const start = useCallback(() => startGame(backupOn), [startGame, backupOn]);
  const pct = launch.total > 0 ? Math.min(100, Math.round((launch.current / launch.total) * 100)) : 0;
  const playing = isPlaying(gameRunning, launch);
  return { start, startFromSave, launching, launchingSave, bisectActive, backupOn, setBackupPref, enabled, launch, gameRunning, playing, pct };
}

/** 兼容状态筛选（资产库的「已损坏」「有修复版」快捷筛选） */
export function compatFilter(s: ModSuite, f: "compat_problem" | "compat_unofficial") {
  return f === "compat_problem" ? !!s.compat?.is_problem : s.compat?.status === "unofficial" || !!s.compat?.unofficial_url;
}
