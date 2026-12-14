import { useEffect, useState } from "react";
import {
  Archive,
  Check,
  ChevronDown,
  CloudDownload,
  Gamepad2,
  Keyboard,
  Leaf,
  LoaderCircle,
  Play,
  Settings2,
  Wand2,
  ShieldCheck,
  Zap,
} from "lucide-react";
import type { ModProfile } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatMs, formatNumber } from "../lib/format";
import { Popover, useToast } from "./overlays";
import { ProfileSwitchDialog } from "./ProfileSwitchDialog";
import { HotkeyDirectoryModal } from "./HotkeyDirectoryModal";
import { Toggle } from "./ui";

export function CommandBar() {
  const { health, overview, profiles, gameRunning, launch, setLaunch, settings, navigate, bump, lastScanMs, setLastScanMs, isNative, version } = useApp();
  const toast = useToast();
  const [profileOpen, setProfileOpen] = useState(false);
  const [launchOpen, setLaunchOpen] = useState(false);
  const [switchTarget, setSwitchTarget] = useState<ModProfile | null>(null);
  const [scanning, setScanning] = useState(false);
  const [checking, setChecking] = useState(false);
  const [launching, setLaunching] = useState(false);
  const [backupBeforeLaunch, setBackupBeforeLaunch] = useState<boolean | null>(null);
  const [hotkeysOpen, setHotkeysOpen] = useState(false);
  const [hotkeyConflicts, setHotkeyConflicts] = useState(0);

  // 快捷键冲突徽标：数据变更（启用 / 禁用 / 改配置）后静默刷新
  useEffect(() => {
    let alive = true;
    api
      .listAllHotkeys()
      .then((r) => alive && setHotkeyConflicts(r.conflict_count))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [version]);

  const active = profiles.find((p) => p.is_active) ?? null;
  const c = overview?.counts;
  const enabledComponents = c ? c.enabled_suites + c.partial_suites : 0;
  const problems = (c?.missing_deps_count ?? 0) + (c?.smapi_error_count ?? 0);
  const backupOn = backupBeforeLaunch ?? settings?.auto_backup_save_on_launch ?? true;

  const scan = async (remote: boolean) => {
    const setBusy = remote ? setChecking : setScanning;
    setBusy(true);
    try {
      const r = await api.scanMods({ check_remote: remote, check_paired_translations: remote, check_smapi: remote });
      setLastScanMs(r.scan_ms);
      const cc = r.overview.counts;
      toast.success(
        remote ? "更新检查完成" : `极速扫描完成 · ${formatMs(r.scan_ms)}`,
        remote
          ? `${cc.base_updatable} 个本体可更新，${cc.both_updatable_synced} 个双轨同步，${cc.translation_only_update} 个仅汉化可更`
          : `${formatNumber(cc.total_manifests)} 个 manifest / ${formatNumber(cc.total_suites)} 个 Suite（含 . 前缀禁用目录）`,
      );
      bump();
    } catch (e) {
      toast.error(remote ? "检查更新失败" : "扫描失败", e);
    } finally {
      setBusy(false);
    }
  };

  const doLaunch = async () => {
    setLaunching(true);
    setLaunchOpen(false);
    setLaunch({ phase: "starting", message: "正在启动 StardewModdingAPI.exe …", current: 0, total: enabledComponents, errors: 0, warnings: 0 });
    try {
      const r = await api.launchGame({ backup_bound_save: backupOn, extra_args: settings?.launch_args || null });
      if (r.backup_created) toast.success("已备份绑定存档", `${r.backup_created.farm_name} · ${r.backup_created.label}`);
      if (r.warning) toast.warning("启动提示", r.warning);
      toast.info("SMAPI 已启动", `PID ${r.pid ?? "—"}，正在后台监听 SMAPI-latest.txt`);
      setLaunch({ phase: "loading", message: "SMAPI 正在加载 Mod …" });
      bump();
    } catch (e) {
      setLaunch({ phase: "idle" });
      toast.error("启动失败", e);
    } finally {
      setLaunching(false);
    }
  };

  const loadingPct = launch.total > 0 ? Math.round((launch.current / launch.total) * 100) : 0;

  return (
    <header className="relative z-40 flex h-[52px] shrink-0 items-center gap-2 border-b border-line bg-surface px-3 shadow-[0_1px_0_rgba(84,66,38,0.03)]">
      {/* 品牌 */}
      <div className="flex shrink-0 items-center gap-2 pr-1">
        <div className="flex size-8 items-center justify-center rounded-[10px] bg-pine text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]">
          <Leaf className="size-[18px]" />
        </div>
        <div className="hidden leading-tight xl:block">
          <p className="text-[13.5px] font-semibold tracking-tight text-ink">星露谷 Mod 管理器</p>
          <p className="text-[10.5px] text-ink-mute">SDV Mod Manager</p>
        </div>
        <span className="num hidden rounded-md border border-pine-line bg-pine-soft px-1.5 py-px text-[10.5px] font-semibold text-pine lg:inline">
          v{health?.version ?? "1.2.0"} Rust 便携版
        </span>
        {!isNative && (
          <span className="hidden rounded-md border border-amber-line bg-amber-soft px-1.5 py-px text-[10.5px] font-semibold text-amber-ink 2xl:inline" title="非 Tauri 环境：使用内存 Mock 后端">
            浏览器预览
          </span>
        )}
      </div>

      <div className="mx-1 h-6 w-px bg-line" />

      {/* 预设快速切换 */}
      <div className="relative min-w-0">
        <button
          type="button"
          onClick={() => setProfileOpen((v) => !v)}
          className="flex h-9 max-w-[280px] min-w-0 items-center gap-2 rounded-lg border border-line bg-canvas px-2.5 text-left transition-colors hover:border-line-strong hover:bg-linen/60"
          title="切换 Mod 组合预设"
        >
          <span className="size-2.5 shrink-0 rounded-full ring-2 ring-white" style={{ background: active?.color ?? "#b3aa9b" }} />
          <span className="min-w-0 leading-tight">
            <span className="block truncate text-[12.5px] font-semibold text-ink">{active?.name ?? "未激活预设"}</span>
            <span className="num block truncate text-[10.5px] text-ink-mute">
              {active ? `${formatNumber(active.enabled_count)} 启用 · ${formatNumber(active.disabled_count)} 禁用` : "点击选择预设"}
            </span>
          </span>
          <ChevronDown className="size-3.5 shrink-0 text-ink-faint" />
        </button>
        <Popover open={profileOpen} onClose={() => setProfileOpen(false)} className="w-[320px]">
          <div className="border-b border-line px-3 py-2 text-[11.5px] font-semibold text-ink-mute">Mod 组合预设 · 切换前预演差分</div>
          <ul className="max-h-[320px] overflow-y-auto p-1.5">
            {profiles.map((p) => (
              <li key={p.id}>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    if (!p.is_active) setSwitchTarget(p);
                  }}
                  className={cx(
                    "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left transition-colors",
                    p.is_active ? "bg-pine-soft" : "hover:bg-linen",
                  )}
                >
                  <span className="h-8 w-1 shrink-0 rounded-full" style={{ background: p.color }} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[13px] font-medium text-ink">{p.name}</span>
                    <span className="num block text-[11px] text-ink-mute">
                      {formatNumber(p.enabled_count)} 启用 · {formatNumber(p.disabled_count)} 禁用
                      {p.bound_save_folder ? " · 已绑定存档" : ""}
                    </span>
                  </span>
                  {p.is_active && <Check className="size-4 shrink-0 text-pine" />}
                </button>
              </li>
            ))}
          </ul>
          <button
            type="button"
            onClick={() => {
              setProfileOpen(false);
              navigate("profiles", { tab: "profiles" });
            }}
            className="flex w-full items-center gap-2 border-t border-line px-3 py-2 text-[12px] font-medium text-pine hover:bg-pine-soft"
          >
            <Settings2 className="size-3.5" /> 管理预设与存档绑定
          </button>
          <button
            type="button"
            onClick={() => {
              setProfileOpen(false);
              navigate("profiles", { tab: "wizard" });
            }}
            className="flex w-full items-center gap-2 border-t border-line px-3 py-2 text-[12px] font-medium text-plum hover:bg-plum-soft"
          >
            <Wand2 className="size-3.5" /> 新建存档方案向导（选农场地图 / 美化）
          </button>
        </Popover>
      </div>

      <div className="flex-1" />

      {/* 快速工具栏 */}
      <div className="flex shrink-0 items-center gap-1.5">
        <button
          type="button"
          onClick={() => setHotkeysOpen(true)}
          className="relative flex h-9 items-center gap-1.5 rounded-lg border border-line bg-surface px-2.5 text-[12.5px] font-medium text-ink shadow-card transition-colors hover:border-line-strong hover:bg-linen/60"
          title={hotkeyConflicts > 0 ? `快捷键速查 · ${hotkeyConflicts} 组按键冲突` : "全局快捷键速查 & 冲突雷达"}
          aria-label="快捷键速查"
        >
          <Keyboard className="size-4 text-ink-soft" />
          <span className="hidden md:inline">快捷键</span>
          {hotkeyConflicts > 0 && (
            <span className="num rounded bg-clay px-1 text-[10.5px] font-semibold text-white" data-testid="hotkey-conflict-badge">
              {hotkeyConflicts}
            </span>
          )}
        </button>
        <button
          type="button"
          onClick={() => scan(false)}
          disabled={scanning}
          className="flex h-9 items-center gap-1.5 rounded-lg border border-line bg-surface px-2.5 text-[12.5px] font-medium text-ink shadow-card transition-colors hover:border-line-strong hover:bg-linen/60 disabled:opacity-70"
          title="Rust 多线程并发扫描 Mods/（含 . 前缀禁用目录）"
        >
          {scanning ? <LoaderCircle className="size-4 animate-spin text-pine" /> : <Zap className="size-4 text-amber" />}
          <span className="hidden md:inline">极速扫描</span>
          {lastScanMs != null && (
            <span className="num rounded bg-amber-soft px-1 text-[10.5px] font-semibold text-amber-ink">{formatMs(lastScanMs)}</span>
          )}
        </button>
        <button
          type="button"
          onClick={() => scan(true)}
          disabled={checking}
          className="flex h-9 items-center gap-1.5 rounded-lg border border-line bg-surface px-2.5 text-[12.5px] font-medium text-ink shadow-card transition-colors hover:border-line-strong hover:bg-linen/60 disabled:opacity-70"
          title="并发查询 SMAPI v3.0 / Nexus / GitHub 更新与配对汉化"
        >
          {checking ? <LoaderCircle className="size-4 animate-spin text-mist" /> : <CloudDownload className="size-4 text-mist" />}
          <span className="hidden md:inline">检查更新</span>
          {(c?.base_updatable ?? 0) > 0 && (
            <span className="num rounded bg-mist-soft px-1 text-[10.5px] font-semibold text-mist">{c?.base_updatable}</span>
          )}
        </button>
        <div
          className={cx(
            "hidden h-9 items-center gap-1.5 rounded-lg border px-2.5 text-[12px] font-medium lg:flex",
            gameRunning ? "border-pine-line bg-pine-soft text-pine" : "border-line bg-canvas text-ink-mute",
          )}
          title={gameRunning ? "检测到 StardewModdingAPI.exe 正在运行：已锁定 Mods 写操作" : "游戏未运行"}
        >
          <span className="relative flex size-2">
            {gameRunning && <span className="absolute inline-flex size-full animate-ping rounded-full bg-pine opacity-60" />}
            <span className={cx("relative inline-flex size-2 rounded-full", gameRunning ? "bg-pine" : "bg-ink-faint")} />
          </span>
          <Gamepad2 className="size-3.5" />
          {gameRunning ? "游戏运行中" : "游戏未运行"}
        </div>
      </div>

      <div className="mx-1 h-6 w-px bg-line" />

      {/* 启动 SMAPI */}
      <div className="relative flex shrink-0 items-center">
        {gameRunning || launch.phase === "starting" ? (
          <div className="flex h-9 min-w-[188px] items-center gap-2 rounded-lg border border-pine-line bg-pine-soft px-3">
            {launch.phase === "ready" ? (
              <ShieldCheck className="size-4 text-pine" />
            ) : (
              <LoaderCircle className="size-4 animate-spin text-pine" />
            )}
            <div className="min-w-0 flex-1 leading-tight">
              <p className="truncate text-[12px] font-semibold text-pine">
                {launch.phase === "ready" ? "游戏中 · SMAPI 已就绪" : launch.phase === "starting" ? "正在启动…" : `加载中 ${loadingPct}%`}
              </p>
              <div className="mt-0.5 h-1 w-full overflow-hidden rounded-full bg-pine-line/60">
                <div
                  className={cx("h-full rounded-full bg-pine transition-[width] duration-500", launch.phase === "starting" && "stripe-progress w-full")}
                  style={launch.phase === "starting" ? undefined : { width: `${launch.phase === "ready" ? 100 : loadingPct}%` }}
                />
              </div>
            </div>
            {launch.errors > 0 && launch.phase === "ready" && (
              <button
                type="button"
                onClick={() => navigate("diagnostics", { tab: "log" })}
                className="num rounded bg-clay px-1.5 text-[10.5px] font-semibold text-white"
                title="查看 SMAPI 红字报错"
              >
                {launch.errors} 报错
              </button>
            )}
          </div>
        ) : (
          <>
            <button
              type="button"
              onClick={doLaunch}
              disabled={launching}
              className="relative flex h-9 items-center gap-2 rounded-l-lg bg-pine pr-3 pl-3 text-white shadow-[0_1px_0_rgba(0,0,0,0.08),inset_0_1px_0_rgba(255,255,255,0.14)] transition-colors hover:bg-pine-hover disabled:opacity-70"
              title={`一键启动 StardewModdingAPI.exe · ${enabledComponents} 个已启用 Mod`}
            >
              {launching ? <LoaderCircle className="size-4 animate-spin" /> : <Play className="size-4 fill-white" />}
              <span className="text-[13px] font-semibold">启动 SMAPI</span>
              <span className="num rounded-md bg-white/18 px-1.5 text-[10.5px] font-semibold">{formatNumber(enabledComponents)}</span>
              {problems > 0 && (
                <span className="absolute -top-1 -right-1 flex size-3.5 items-center justify-center rounded-full bg-clay ring-2 ring-surface" title={`${problems} 个缺前置 / SMAPI 报错`} />
              )}
            </button>
            <button
              type="button"
              onClick={() => setLaunchOpen((v) => !v)}
              className="flex h-9 items-center rounded-r-lg border-l border-white/20 bg-pine px-1.5 text-white hover:bg-pine-hover"
              aria-label="启动选项"
            >
              <ChevronDown className="size-4" />
            </button>
            <Popover open={launchOpen} onClose={() => setLaunchOpen(false)} anchorClass="right-0 top-full mt-1.5" className="w-[300px]">
              <div className="space-y-3 p-3">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <p className="flex items-center gap-1.5 text-[13px] font-semibold text-ink">
                      <Archive className="size-4 text-pine" /> 启动前备份存档
                    </p>
                    <p className="mt-0.5 text-[11.5px] text-ink-mute">
                      {active?.bound_save_folder ? `自动备份绑定存档：${active.bound_save_folder}` : "当前预设未绑定存档"}
                    </p>
                  </div>
                  <Toggle checked={backupOn} onChange={setBackupBeforeLaunch} size="sm" label="启动前备份存档" />
                </div>
                <div className="rounded-lg bg-canvas px-2.5 py-2 text-[11.5px] text-ink-soft">
                  <p className="num">将加载 {formatNumber(enabledComponents)} 个已启用 Mod（Suite）</p>
                  {problems > 0 && (
                    <button type="button" className="mt-1 font-medium text-clay hover:underline" onClick={() => navigate("diagnostics")}>
                      ● {c?.missing_deps_count ?? 0} 个缺前置 · {c?.smapi_error_count ?? 0} 个 SMAPI 报错，启动前去体检 →
                    </button>
                  )}
                  {settings?.launch_args && <p className="num mt-1 truncate text-ink-mute">参数：{settings.launch_args}</p>}
                </div>
              </div>
            </Popover>
          </>
        )}
      </div>

      <ProfileSwitchDialog profile={switchTarget} onClose={() => setSwitchTarget(null)} />
      <HotkeyDirectoryModal open={hotkeysOpen} onClose={() => setHotkeysOpen(false)} onLoaded={(r) => setHotkeyConflicts(r.conflict_count)} />
    </header>
  );
}
