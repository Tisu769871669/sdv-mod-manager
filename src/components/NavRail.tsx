import type { ReactNode } from "react";
import {
  Boxes,
  ChevronsLeft,
  ChevronsRight,
  FolderOpen,
  HardDriveDownload,
  History,
  Languages,
  LayoutDashboard,
  Link2,
  Search,
  Settings,
  Stethoscope,
  UsersRound,
} from "lucide-react";
import { useApp, type ViewId } from "../lib/app-context";
import { api } from "../lib/tauri-bridge";
import { cx, formatNumber } from "../lib/format";
import { useToast } from "./overlays";

interface NavItem {
  id: ViewId;
  label: string;
  icon: ReactNode;
  badge?: number;
  tone?: "clay" | "amber" | "pine" | "stone";
  hint?: string;
}

export function NavRail() {
  const { view, navigate, overview, profiles, railCollapsed: collapsed, setRailCollapsed } = useApp();
  const toast = useToast();
  const c = overview?.counts;
  const items: NavItem[] = [
    { id: "overview", label: "总览", icon: <LayoutDashboard className="size-[18px]" /> },
    { id: "library", label: "Mod 资产库", icon: <Boxes className="size-[18px]" />, badge: c?.total_suites, tone: "stone" },
    { id: "search", label: "搜索与发现", icon: <Search className="size-[18px]" />, hint: "本地检索 + N 网在线搜装" },
    {
      id: "diagnostics",
      label: "依赖与日志医生",
      icon: <Stethoscope className="size-[18px]" />,
      badge: c ? c.missing_deps_count + c.smapi_error_count + c.duplicate_ids_count : undefined,
      tone: "clay",
      hint: c ? `SMAPI 报错 ${c.smapi_error_count} · 缺前置 ${c.missing_deps_count} · 重复 ID ${c.duplicate_ids_count}` : "SMAPI 报错",
    },
    {
      id: "updates",
      label: "更新与暂存台",
      icon: <HardDriveDownload className="size-[18px]" />,
      badge: c ? c.base_updatable + c.translation_only_update + c.staged_archives : undefined,
      tone: "amber",
      hint: "可更新 + 暂存待安装",
    },
    { id: "workshop", label: "汉化工坊", icon: <Languages className="size-[18px]" />, badge: c?.overlay_unpaired, tone: "amber", hint: "未配对覆盖汉化" },
    { id: "profiles", label: "预设与存档", icon: <UsersRound className="size-[18px]" />, badge: profiles.length || undefined, tone: "stone" },
    { id: "history", label: "时光机与回收站", icon: <History className="size-[18px]" />, badge: c?.trash_count || undefined, tone: "stone", hint: "回收站条目" },
    { id: "settings", label: "便携设置", icon: <Settings className="size-[18px]" /> },
  ];

  const badgeCls = (tone: NavItem["tone"], active: boolean) =>
    tone === "clay"
      ? "bg-clay text-white"
      : tone === "amber"
        ? "bg-amber-soft text-amber-ink border border-amber-line"
        : active
          ? "bg-pine-soft text-pine"
          : "bg-linen text-ink-mute";

  return (
    <nav
      className={cx(
        "flex shrink-0 flex-col border-r border-line bg-linen/50 transition-[width] duration-200",
        collapsed ? "w-[60px]" : "w-[216px]",
      )}
      aria-label="主导航"
    >
      <div className="scroll-thin flex-1 space-y-0.5 overflow-y-auto px-2 py-3">
        {items.map((it, idx) => {
          const active = view === it.id;
          return (
            <div key={it.id}>
              {(idx === 1 || idx === 5 || idx === 7) && <div className="mx-2 my-2 h-px bg-line" />}
              <button
                type="button"
                onClick={() => navigate(it.id)}
                aria-label={it.label}
                aria-current={active ? "page" : undefined}
                title={collapsed ? `${it.label}${it.badge ? ` (${it.badge})` : ""}` : it.hint}
                className={cx(
                  "group relative flex h-9 w-full items-center gap-2.5 rounded-lg text-[13px] font-medium transition-colors",
                  collapsed ? "justify-center px-0" : "px-2.5",
                  active ? "bg-surface text-ink shadow-card" : "text-ink-soft hover:bg-surface/70 hover:text-ink",
                )}
              >
                {active && <span className="absolute top-2 bottom-2 left-0 w-[3px] rounded-r-full bg-pine" />}
                <span className={cx("shrink-0", active ? "text-pine" : "text-ink-mute group-hover:text-ink-soft")}>{it.icon}</span>
                {!collapsed && <span className="min-w-0 flex-1 truncate text-left">{it.label}</span>}
                {it.badge != null && it.badge > 0 && (!collapsed || it.tone === "clay" || it.tone === "amber") && (
                  <span
                    className={cx(
                      "num shrink-0 rounded-full text-[10.5px] leading-[17px] font-semibold",
                      collapsed ? "absolute -top-1 -right-1 min-w-[16px] px-1 text-[9px] leading-[15px] ring-2 ring-linen" : "px-1.5",
                      badgeCls(it.tone, active),
                    )}
                  >
                    {it.badge > 999 ? "999+" : formatNumber(it.badge)}
                  </span>
                )}
              </button>
            </div>
          );
        })}
      </div>

      <div className="space-y-1 border-t border-line px-2 py-2">
        {!collapsed && overview && (
          <button
            type="button"
            onClick={() =>
              api
                .openPathInExplorer({ path: overview.portable_data_dir })
                .then((r) => r.message && toast.info("资源管理器", r.message))
                .catch((e) => toast.error("打开失败", e))
            }
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-[11.5px] text-ink-mute hover:bg-surface/70 hover:text-ink"
            title={overview.portable_data_dir}
          >
            <FolderOpen className="size-3.5 shrink-0 text-pine" />
            <span className="min-w-0 flex-1 truncate">便携数据 ./data/</span>
          </button>
        )}
        {!collapsed && overview && (
          <div className="flex items-center gap-2 px-2.5 py-1 text-[11.5px] text-ink-mute" title="nxm:// 协议注册状态">
            <Link2 className={cx("size-3.5 shrink-0", overview.nxm_registered ? "text-pine" : "text-ink-faint")} />
            <span className="truncate">nxm:// {overview.nxm_registered ? "已接管" : "未注册"}</span>
            <span className={cx("ml-auto rounded px-1 text-[10px] font-semibold", overview.nexus_account_mode === "premium" ? "bg-amber-soft text-amber-ink" : "bg-linen text-ink-mute")}>
              {overview.nexus_account_mode === "premium" ? "Premium" : "Free"}
            </span>
          </div>
        )}
        <button
          type="button"
          onClick={() => setRailCollapsed(!collapsed)}
          className={cx(
            "flex h-8 w-full items-center gap-2 rounded-lg text-[12px] text-ink-mute hover:bg-surface/70 hover:text-ink",
            collapsed ? "justify-center" : "px-2.5",
          )}
          title={collapsed ? "展开导航" : "收起导航"}
        >
          {collapsed ? <ChevronsRight className="size-4" /> : <ChevronsLeft className="size-4" />}
          {!collapsed && "收起导航"}
        </button>
      </div>
    </nav>
  );
}
