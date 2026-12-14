import { useState, useSyncExternalStore } from "react";
import type { ModSuite } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { Inbox, Layers, Map as MapIcon, Mountain, Package, Palette, Sofa, Users, Wrench, type LucideIcon } from "lucide-react";
import { cx } from "../lib/format";

// ── 本地封面缓存（get_avatar_batch 批量拉取，去抖合并请求） ──
const cache = new Map<string, string | null>();
const pending = new Set<string>();
const subs = new Set<() => void>();
let timer: number | null = null;
let epoch = 0;

function notify() {
  epoch++;
  subs.forEach((f) => f());
}

function flush() {
  timer = null;
  const keys = [...pending];
  pending.clear();
  if (keys.length === 0) return;
  for (let i = 0; i < keys.length; i += 200) {
    const chunk = keys.slice(i, i + 200);
    api
      .getAvatarBatch({ suite_keys: chunk })
      .then((res) => {
        for (const k of chunk) cache.set(k, res[k] ?? null);
        notify();
      })
      .catch(() => {
        for (const k of chunk) cache.set(k, null);
        notify();
      });
  }
}

function request(key: string) {
  if (cache.has(key) || pending.has(key)) return;
  pending.add(key);
  if (timer === null) timer = window.setTimeout(flush, 30);
}

export const avatarStore = {
  set(key: string, url: string | null) {
    cache.set(key, url);
    notify();
  },
  invalidateAll() {
    cache.clear();
    notify();
  },
};

function useAvatarUrl(key: string, wanted: boolean): string | null | undefined {
  useSyncExternalStore(
    (cb) => {
      subs.add(cb);
      return () => subs.delete(cb);
    },
    () => epoch,
  );
  if (!wanted) return null;
  if (!cache.has(key)) request(key);
  return cache.get(key);
}

// ── 无封面兜底：按分类区分的低饱和中性渐变 + 分类图标 + 模组名排版（Cover） ──
const CAT_STYLE: { re: RegExp; hue: number; icon: LucideIcon; label: string }[] = [
  { re: /前置|框架|core/i, hue: 220, icon: Layers, label: "前置" },
  { re: /功能/, hue: 200, icon: Wrench, label: "功能" },
  { re: /美化|立绘|肖像/, hue: 330, icon: Palette, label: "美化" },
  { re: /NPC|村民/i, hue: 28, icon: Users, label: "NPC" },
  { re: /家具|装饰/, hue: 40, icon: Sofa, label: "家具" },
  { re: /地图|农场/, hue: 120, icon: MapIcon, label: "地图" },
  { re: /SVE|东斯卡普|里村|阳莓村|扩展/i, hue: 160, icon: Mountain, label: "扩展" },
  { re: /待整理/, hue: 0, icon: Inbox, label: "待整理" },
];
function catStyle(category: string) {
  return CAT_STYLE.find((c) => c.re.test(category)) ?? { hue: 260, icon: Package, label: "" };
}

function cleanName(name: string): string {
  return name.replace(/^\[[^\]]*\]\s*/, "").trim();
}

const SIZES = {
  xs: "size-6 rounded-[6px]",
  sm: "size-7 rounded-[7px]",
  md: "size-9 rounded-[9px]",
  lg: "size-12 rounded-ctl",
} as const;
const ICON = { xs: "size-3", sm: "size-3.5", md: "size-4", lg: "size-5" } as const;

export type AvatarSuite = Pick<ModSuite, "suite_key" | "display_name" | "category"> &
  Partial<Pick<ModSuite, "thumbnail_url" | "has_local_avatar">>;

export function ModAvatar({
  suite,
  localDataUrl,
  size = "md",
  className,
  cover,
}: {
  suite: AvatarSuite;
  localDataUrl?: string | null;
  size?: keyof typeof SIZES;
  className?: string;
  /** 封面卡片模式：填满父容器（aspect 由父级决定） */
  cover?: boolean;
}) {
  const stored = useAvatarUrl(suite.suite_key, !localDataUrl && !!suite.has_local_avatar);
  const [failed, setFailed] = useState<string | null>(null);
  const remote = suite.thumbnail_url && failed !== suite.thumbnail_url ? suite.thumbnail_url : null;
  const src = localDataUrl || stored || remote || null;
  const cat = catStyle(suite.category);
  const Icon = cat.icon;
  const base = cover ? "size-full" : SIZES[size];

  if (src) {
    return (
      <img
        src={src}
        alt=""
        loading="lazy"
        decoding="async"
        draggable={false}
        onError={() => {
          if (src === suite.thumbnail_url) setFailed(src);
          else if (stored && src === stored) avatarStore.set(suite.suite_key, null);
        }}
        className={cx("shrink-0 bg-fill object-cover", base, !cover && "shadow-[inset_0_0_0_0.5px_var(--c-sep)]", className)}
      />
    );
  }
  if (cover) {
    return (
      <span aria-hidden data-ph="" className={cx("cover-ph relative flex size-full flex-col justify-between overflow-hidden p-[7%] select-none [container-type:inline-size]", className)} style={{ ["--ph-h" as string]: cat.hue }}>
        <Icon className="size-[14%] min-h-4 min-w-4 opacity-70" style={{ strokeWidth: 1.5 }} />
        <span className="line-clamp-2 text-[clamp(12px,7.5cqw,20px)] leading-[1.15] font-semibold tracking-[-0.01em]">{cleanName(suite.display_name)}</span>
      </span>
    );
  }
  return (
    <span aria-hidden data-ph="" className={cx("cover-ph flex shrink-0 items-center justify-center select-none", base, className)} style={{ ["--ph-h" as string]: cat.hue }}>
      <Icon className={cx(ICON[size], "opacity-80")} style={{ strokeWidth: 1.5 }} />
    </span>
  );
}
