import { useState, useSyncExternalStore } from "react";
import type { ModSuite } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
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

// ── 分类着色字母徽标（永不破图） ──
const TINTS = [
  { bg: "#e7f0ea", fg: "#2f6b4f", ring: "#c3d9cb" },
  { bg: "#fbf0de", fg: "#8f5a12", ring: "#efd4a8" },
  { bg: "#e6eef6", fg: "#2e6699", ring: "#bdd0e4" },
  { bg: "#f2eaf5", fg: "#7a4f8c", ring: "#dccbe4" },
  { bg: "#fae9e5", fg: "#9c3424", ring: "#f0c4bb" },
  { bg: "#f3ede2", fg: "#5c5448", ring: "#d8cfbf" },
];

function tintFor(category: string) {
  let h = 0;
  for (let i = 0; i < category.length; i++) h = (h * 31 + category.charCodeAt(i)) >>> 0;
  return TINTS[h % TINTS.length];
}

function monogram(name: string): string {
  const clean = name.replace(/^\[[^\]]*\]\s*/, "").trim();
  const cjk = clean.match(/[一-鿿]/);
  if (cjk && clean.indexOf(cjk[0]) < 2) return clean.slice(clean.indexOf(cjk[0]), clean.indexOf(cjk[0]) + 1);
  const words = clean.split(/[\s\-_:()（）]+/).filter((w) => /^[A-Za-z0-9]/.test(w));
  if (words.length >= 2) return (words[0][0] + words[1][0]).toUpperCase();
  return (words[0]?.slice(0, 2) ?? clean.slice(0, 1)).toUpperCase() || "?";
}

const SIZES = {
  xs: "size-6 rounded-md text-[9.5px]",
  sm: "size-7 rounded-md text-[10.5px]",
  md: "size-9 rounded-lg text-[12px]",
  lg: "size-14 rounded-xl text-[17px]",
} as const;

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
  const tint = tintFor(suite.category);
  const base = cover ? "size-full rounded-none text-[28px]" : SIZES[size];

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
        className={cx("shrink-0 border border-[#e3d8c6] bg-linen object-cover", base, cover && "border-0", className)}
      />
    );
  }
  return (
    <span
      aria-hidden
      data-ph=""
      className={cx("flex shrink-0 items-center justify-center border font-semibold tracking-tight select-none", base, className)}
      style={{
        ["--ph" as string]: tint.fg,
        background: cover ? `linear-gradient(140deg, ${tint.bg}, #fff 120%)` : tint.bg,
        color: tint.fg,
        borderColor: cover ? "transparent" : tint.ring,
      }}
    >
      {monogram(suite.display_name)}
    </span>
  );
}
