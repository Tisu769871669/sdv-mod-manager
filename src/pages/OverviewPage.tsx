import type { ReactNode } from "react";
import {
  AlertTriangle,
  ArrowRight,
  Boxes,
  CloudDownload,
  Cpu,
  FileArchive,
  FileText,
  FolderOpen,
  Gamepad2,
  HardDrive,
  Languages,
  LayoutDashboard,
  Link2,
  PackageCheck,
  Power,
  Sparkles,
  Stethoscope,
  Timer,
  UsersRound,
  Wand2,
} from "lucide-react";
import { api, isTauriRuntime, openExternalUrl, pickArchiveFiles } from "../lib/tauri-bridge";
import { useApp } from "../lib/app-context";
import { cx, formatBeijing, formatBytes, formatMs, formatNumber, formatRelative } from "../lib/format";
import { useToast } from "../components/overlays";
import { Badge, Button, ErrorState, LoadingBlock, ViewHeader } from "../components/ui";

export default function OverviewPage() {
  const { overview: o, coreError, refreshCore, navigate, lastScanMs, profiles } = useApp();
  const toast = useToast();

  if (coreError && !o) return <ErrorState error={coreError} onRetry={refreshCore} title="无法读取总览" />;
  if (!o) return <LoadingBlock rows={8} />;
  const c = o.counts;
  const active = profiles.find((p) => p.is_active);
  const maxCat = Math.max(1, ...o.categories.map((x) => x.total));

  const openPath = async (path: string) => {
    try {
      const r = await api.openPathInExplorer({ path });
      if (!isTauriRuntime() && r.message) toast.info("资源管理器", r.message);
    } catch (e) {
      toast.error("打开失败", e);
    }
  };

  const importArchives = async () => {
    const paths = await pickArchiveFiles();
    if (paths.length === 0) {
      if (!isTauriRuntime()) toast.info("浏览器预览模式", "原生文件选择器仅在桌面版可用；可直接把压缩包拖进窗口体验导入。");
      return;
    }
    try {
      const items = await api.stageArchivePaths({ paths, default_category: null });
      toast.success(`已导入 ${items.length} 个压缩包到暂存台`);
      navigate("updates", { tab: "staging" });
    } catch (e) {
      toast.error("导入失败", e);
    }
  };

  return (
    <>
      <ViewHeader
        title="总览"
        icon={<LayoutDashboard className="size-[18px]" />}
        description={`上次扫描 ${formatBeijing(o.last_scan_at)}（${formatRelative(o.last_scan_at)}）· 上次检查更新 ${formatRelative(o.last_check_at)}`}
        actions={
          <>
            <Button size="sm" variant="secondary" icon={<FolderOpen className="size-3.5" />} onClick={() => openPath(o.mods_dir)}>
              打开 Mods 目录
            </Button>
            <Button size="sm" variant="primary" icon={<Boxes className="size-3.5" />} onClick={() => navigate("library")}>
              进入 Mod 资产库
            </Button>
          </>
        }
      />
      <div className="scroll-thin min-h-0 flex-1 space-y-4 overflow-y-auto p-5">
        {o.stardrop_path_mismatch.detected && (
          <div className="flex items-start gap-3 rounded-xl border border-amber-line bg-amber-soft px-4 py-3">
            <AlertTriangle className="mt-0.5 size-5 shrink-0 text-amber" />
            <div className="min-w-0 flex-1 text-[12.5px]">
              <p className="font-semibold text-amber-ink">检测到 Stardrop 路径漂移</p>
              <p className="mt-0.5 text-ink-soft">
                Stardrop 管理的目录 <code className="num rounded bg-white/70 px-1">{o.stardrop_path_mismatch.stardrop_path}</code> 与当前生效的{" "}
                <code className="num rounded bg-white/70 px-1">{o.stardrop_path_mismatch.active_path}</code> 不一致。SMAPI 只会加载后者，请勿在两边同时管理 Mod。
              </p>
            </div>
            <Button size="xs" variant="secondary" onClick={() => navigate("settings")}>
              检查路径
            </Button>
          </div>
        )}

        {/* Hero 状态条 */}
        <div className="card grid grid-cols-2 divide-line overflow-hidden lg:grid-cols-4 xl:grid-cols-7 xl:divide-x">
          <HeroCell icon={<Gamepad2 className="size-4" />} label="星露谷物语" value={o.game_version ?? "—"} sub={o.game_running ? "运行中" : "未运行"} subTone={o.game_running ? "pine" : undefined} />
          <HeroCell
            icon={<Cpu className="size-4" />}
            label="SMAPI"
            value={o.smapi_installed_version ?? "—"}
            sub={o.smapi_update_available ? `可更新 → ${o.smapi_latest_version}` : "已最新"}
            subTone={o.smapi_update_available ? "amber" : "pine"}
            onClick={o.smapi_update_url ? () => openExternalUrl(o.smapi_update_url!) : undefined}
          />
          <HeroCell icon={<Timer className="size-4" />} label="Rust 极速扫描" value={formatMs(lastScanMs ?? o.last_scan_ms)} sub={`${formatNumber(c.total_manifests)} 个 manifest`} accent />
          <HeroCell
            icon={<UsersRound className="size-4" />}
            label="当前预设"
            value={o.active_profile_name ?? "未激活"}
            sub={active?.bound_save_folder ? `绑定 ${active.bound_save_folder.split("_")[0]}` : "未绑定存档"}
            onClick={() => navigate("profiles")}
            dot={active?.color}
          />
          <HeroCell icon={<HardDrive className="size-4" />} label="便携数据" value="./data/" sub="零 AppData 写入" subTone="pine" onClick={() => openPath(o.portable_data_dir)} />
          <HeroCell
            icon={<Link2 className="size-4" />}
            label="nxm:// 协议"
            value={o.nxm_registered ? "已接管" : "未注册"}
            sub={o.nexus_account_mode === "premium" ? "Nexus Premium" : "Nexus 免费账户"}
            subTone={o.nexus_account_mode === "premium" ? "amber" : undefined}
            onClick={() => navigate("updates", { tab: "staging" })}
          />
          <HeroCell icon={<HardDrive className="size-4" />} label="Mods 总体积" value={formatBytes(o.categories.reduce((n, x) => n + x.disk_bytes, 0))} sub={`${o.categories.length} 个分类目录`} />
        </div>

        {/* KPI */}
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-3 xl:grid-cols-6">
          <Kpi
            icon={<Boxes className="size-4" />}
            label="Mod 套件 / manifest"
            value={formatNumber(c.total_suites)}
            extra={<span className="num">{formatNumber(c.total_manifests)} manifest</span>}
            onClick={() => navigate("library", { bucket: "all" })}
          />
          <Kpi
            icon={<Power className="size-4" />}
            label="已启用 / 已禁用"
            value={
              <>
                <span className="text-pine">{formatNumber(c.enabled_suites)}</span>
                <span className="text-[16px] text-ink-faint"> / {formatNumber(c.disabled_suites)}</span>
              </>
            }
            extra={c.partial_suites > 0 ? `${c.partial_suites} 个部分启用` : "全部状态一致"}
            onClick={() => navigate("library", { bucket: "disabled" })}
          />
          <Kpi
            icon={<CloudDownload className="size-4" />}
            label="可更新 · 双轨同步"
            value={formatNumber(c.base_updatable)}
            tone="mist"
            extra={`${c.both_updatable_synced} 双轨同步 · ${c.translation_lagging} 汉化滞后 · ${c.github_auto_updatable} 可自动`}
            onClick={() => navigate("updates", { tab: "queue" })}
          />
          <Kpi
            icon={<Stethoscope className="size-4" />}
            label="缺前置 / SMAPI 报错"
            value={
              <>
                <span className="text-clay">{c.missing_deps_count}</span>
                <span className="text-[16px] text-ink-faint"> / {c.smapi_error_count}</span>
              </>
            }
            extra={`${c.duplicate_ids_count} 重复 ID · ${c.smapi_warning_count} 黄字警告`}
            alert={c.missing_deps_count + c.smapi_error_count > 0}
            onClick={() => navigate("diagnostics")}
          />
          <Kpi
            icon={<Languages className="size-4" />}
            label="未配对覆盖汉化"
            value={formatNumber(c.overlay_unpaired)}
            tone="amber"
            extra={`${c.paired_translations} 已配对 · ${c.direct_cn_warning} 直改高危`}
            onClick={() => navigate("workshop", { tab: "pairings" })}
          />
          <Kpi
            icon={<FileArchive className="size-4" />}
            label="暂存待安装"
            value={formatNumber(c.staged_archives)}
            tone="pine"
            extra={`${c.deferred_count} 个暂缓更新 · 回收站 ${c.trash_count}`}
            onClick={() => navigate("updates", { tab: "staging" })}
          />
        </div>

        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_340px]">
          {/* 分类分布 */}
          <section className="card">
            <div className="flex items-center justify-between border-b border-line px-4 py-3">
              <h3 className="text-[13.5px] font-semibold text-ink">中文分类目录分布</h3>
              <span className="text-[11.5px] text-ink-mute">点击直接进入资产库筛选</span>
            </div>
            <div className="grid grid-cols-1 gap-2.5 p-3 md:grid-cols-2 2xl:grid-cols-3">
              {o.categories.map((cat) => (
                <button
                  key={cat.name}
                  type="button"
                  onClick={() => navigate("library", { category: cat.name })}
                  className="group rounded-xl border border-line bg-canvas/60 px-3.5 py-3 text-left transition-all hover:-translate-y-px hover:border-pine-line hover:bg-surface hover:shadow-card"
                >
                  <div className="flex items-center gap-2">
                    <FolderOpen className="size-4 text-amber" />
                    <span className="min-w-0 flex-1 truncate text-[13px] font-semibold text-ink">{cat.name}</span>
                    <span className="num text-[12px] text-ink-soft">{cat.total}</span>
                    <ArrowRight className="size-3.5 text-ink-faint opacity-0 transition-opacity group-hover:opacity-100" />
                  </div>
                  <div className="mt-2 flex h-1.5 overflow-hidden rounded-full bg-linen-deep" title={`${cat.enabled} 启用 / ${cat.disabled} 禁用`}>
                    <span className="bg-pine" style={{ width: `${(cat.enabled / maxCat) * 100}%` }} />
                    <span className="bg-amber/70" style={{ width: `${(Math.max(0, cat.total - cat.enabled - cat.disabled) / maxCat) * 100}%` }} />
                    <span className="bg-ink-faint/60" style={{ width: `${(cat.disabled / maxCat) * 100}%` }} />
                  </div>
                  <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[11px] text-ink-mute">
                    <span className="num">{cat.enabled} 启用</span>
                    {cat.disabled > 0 && <span className="num">· {cat.disabled} 禁用</span>}
                    <span className="num">· {formatBytes(cat.disk_bytes)}</span>
                    <span className="flex-1" />
                    {cat.updatable > 0 && (
                      <Badge size="xs" tone="mist">
                        {cat.updatable} 可更新
                      </Badge>
                    )}
                    {cat.issues > 0 && (
                      <Badge size="xs" tone="clay">
                        {cat.issues} 问题
                      </Badge>
                    )}
                  </div>
                </button>
              ))}
            </div>
          </section>

          {/* 快捷操作 */}
          <section className="space-y-2.5">
            <h3 className="px-1 text-[12px] font-semibold text-ink-mute">快捷操作</h3>
            <QuickAction icon={<FileArchive className="size-4" />} title="导入 Mod 压缩包" desc="选择 .zip / .7z / .rar，或直接拖入窗口" onClick={importArchives} />
            <QuickAction icon={<FileText className="size-4" />} title="SMAPI 日志医生" desc={`${c.smapi_error_count} 红字报错 · 加载耗时 Top 20`} onClick={() => navigate("diagnostics", { tab: "log" })} tone="clay" />
            <QuickAction icon={<Sparkles className="size-4" />} title="批量发现中文汉化" desc={`${c.overlay_unpaired} 个覆盖汉化尚未绑定来源`} onClick={() => navigate("workshop", { tab: "pairings" })} tone="amber" />
            <QuickAction icon={<Wand2 className="size-4" />} title="新建存档方案向导" desc="选择农场地图 / 美化风格，一键生成预设" onClick={() => navigate("profiles", { tab: "wizard" })} tone="plum" />
            <QuickAction icon={<PackageCheck className="size-4" />} title="打 Vault 里程碑快照" desc="大更新前保存全量 i18n + config" onClick={() => navigate("history", { tab: "vault" })} tone="mist" />
          </section>
        </div>
      </div>
    </>
  );
}

function HeroCell({
  icon,
  label,
  value,
  sub,
  subTone,
  onClick,
  accent,
  dot,
}: {
  icon: ReactNode;
  label: string;
  value: ReactNode;
  sub?: ReactNode;
  subTone?: "pine" | "amber";
  onClick?: () => void;
  accent?: boolean;
  dot?: string;
}) {
  const Comp = onClick ? "button" : "div";
  return (
    <Comp
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={cx("min-w-0 px-4 py-3 text-left", onClick && "transition-colors hover:bg-canvas", accent && "bg-amber-soft/40")}
    >
      <p className="flex items-center gap-1.5 text-[11px] font-medium text-ink-mute">
        {icon}
        {label}
      </p>
      <p className={cx("mt-1 flex min-w-0 items-center gap-1.5 text-[16px] font-semibold", accent ? "num text-amber-ink" : "text-ink")}>
        {dot && <span className="size-2.5 shrink-0 rounded-full" style={{ background: dot }} />}
        <span className="truncate">{value}</span>
      </p>
      {sub && <p className={cx("mt-0.5 truncate text-[11px]", subTone === "pine" ? "text-pine" : subTone === "amber" ? "text-amber-ink" : "text-ink-faint")}>{sub}</p>}
    </Comp>
  );
}

function Kpi({
  icon,
  label,
  value,
  extra,
  tone,
  alert,
  onClick,
}: {
  icon: ReactNode;
  label: string;
  value: ReactNode;
  extra?: ReactNode;
  tone?: "pine" | "mist" | "amber";
  alert?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cx(
        "card group relative flex flex-col items-start gap-1 overflow-hidden px-4 py-3 text-left transition-all hover:-translate-y-px hover:shadow-raised",
        alert && "border-clay-line",
      )}
    >
      {alert && <span className="absolute inset-x-0 top-0 h-0.5 bg-clay" />}
      <span className="flex items-center gap-1.5 text-[11.5px] font-medium text-ink-mute">
        {icon}
        {label}
      </span>
      <span className={cx("num text-[24px] leading-tight font-semibold", tone === "mist" ? "text-mist" : tone === "amber" ? "text-amber-ink" : tone === "pine" ? "text-pine" : "text-ink")}>
        {value}
      </span>
      {extra && <span className="line-clamp-1 text-[11px] text-ink-faint">{extra}</span>}
    </button>
  );
}

function QuickAction({
  icon,
  title,
  desc,
  onClick,
  tone = "pine",
}: {
  icon: ReactNode;
  title: string;
  desc: string;
  onClick: () => void;
  tone?: "pine" | "clay" | "amber" | "mist" | "plum";
}) {
  const cls = {
    pine: "bg-pine-soft text-pine border-pine-line",
    clay: "bg-clay-soft text-clay border-clay-line",
    amber: "bg-amber-soft text-amber-ink border-amber-line",
    mist: "bg-mist-soft text-mist border-mist-line",
    plum: "bg-plum-soft text-plum border-plum-line",
  }[tone];
  return (
    <button
      type="button"
      onClick={onClick}
      className="card group flex w-full items-center gap-3 px-3.5 py-3 text-left transition-all hover:-translate-y-px hover:shadow-raised"
    >
      <span className={cx("flex size-9 shrink-0 items-center justify-center rounded-xl border", cls)}>{icon}</span>
      <span className="min-w-0 flex-1">
        <span className="block text-[13px] font-semibold text-ink">{title}</span>
        <span className="block truncate text-[11.5px] text-ink-mute">{desc}</span>
      </span>
      <ArrowRight className="size-4 text-ink-faint transition-transform group-hover:translate-x-0.5" />
    </button>
  );
}
