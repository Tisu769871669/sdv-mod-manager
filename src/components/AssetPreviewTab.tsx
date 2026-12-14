import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { Image as ImageIcon, ImageOff, Images, Maximize2 } from "lucide-react";
import type { PreviewAssetItem, SuitePreviewResponse } from "../lib/ipc-types";
import { api } from "../lib/tauri-bridge";
import { cx, formatBytes, formatNumber } from "../lib/format";
import { Modal, ModalIcon } from "./overlays";
import type { Tone } from "../lib/labels";
import { Badge, Chip, EmptyState, ErrorState, LoadingBlock, SearchBox, Segmented, Skeleton, Spinner } from "./ui";

export const PREVIEW_KIND: Record<string, { label: string; tone: Tone }> = {
  portrait: { label: "人物立绘", tone: "plum" },
  building_at: { label: "AT 建筑贴图", tone: "amber" },
  fashion_sense: { label: "Fashion Sense 穿搭", tone: "clay" },
  ui_sprite: { label: "UI 与像素贴图", tone: "mist" },
  map_cover: { label: "地图封面", tone: "pine" },
  mixed: { label: "综合素材", tone: "stone" },
};

const BATCH = 20;
const MAX_ITEMS = 120;

/* ───────────── 通用：立绘表情表左上角裁切 / 像素图缩略 ───────────── */

/** 立绘表情表（2 列 × N 行，每格正方形）左上角默认表情的 1:1 裁切。 */
export function PortraitCrop({ src, pixel, className }: { src: string; pixel: boolean; className?: string }) {
  const style: CSSProperties = {
    backgroundImage: `url("${src}")`,
    backgroundSize: "200% auto",
    backgroundPosition: "0% 0%",
    backgroundRepeat: "no-repeat",
    imageRendering: pixel ? "pixelated" : "auto",
  };
  return <div className={cx("aspect-square w-full", className)} style={style} role="img" />;
}

/** 素材缩略图：立绘 → 默认表情裁切；像素图 → 棋盘格 + pixelated；其余 → 等比缩放。 */
export function AssetThumb({
  src,
  isPortraitSheet,
  isPixelArt,
  alt,
  className,
}: {
  src: string | undefined;
  isPortraitSheet: boolean;
  isPixelArt: boolean;
  alt: string;
  className?: string;
}) {
  if (!src) return <Skeleton className={cx("aspect-square w-full rounded-none", className)} />;
  if (isPortraitSheet) return <PortraitCrop src={src} pixel={isPixelArt} className={className} />;
  return (
    <div className={cx("checker flex aspect-square w-full items-center justify-center p-2", className)}>
      <img src={src} alt={alt} draggable={false} className={cx("max-h-full max-w-full object-contain", isPixelArt && "pixelated")} />
    </div>
  );
}

/* ───────────── 通用：灯箱（完整表情表 / 原图） ───────────── */

export interface LightboxImage {
  src: string;
  title: string;
  subtitle?: string;
  width: number;
  height: number;
  isPixelArt: boolean;
  isPortraitSheet: boolean;
  relPath?: string;
  sizeBytes?: number;
}

type Zoom = "1" | "2" | "3" | "fit";

export function ImageLightbox({ image, onClose }: { image: LightboxImage | null; onClose: () => void }) {
  const [zoom, setZoom] = useState<Zoom>("fit");
  const src = image?.src;
  const w = image?.width ?? 0;
  useEffect(() => {
    if (src) setZoom(w <= 160 ? "3" : w <= 320 ? "2" : "fit");
  }, [src, w]);
  if (!image) return null;
  const z = zoom === "fit" ? null : Number(zoom);
  const cell = image.isPortraitSheet ? image.width / 2 : 0;
  const rows = cell ? Math.round(image.height / cell) : 0;
  return (
    <Modal
      open
      onClose={onClose}
      width="max-w-[880px]"
      icon={
        <ModalIcon tone="mist">
          <Maximize2 className="size-4" />
        </ModalIcon>
      }
      title={image.title}
      subtitle={image.subtitle}
    >
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <Segmented
            size="sm"
            value={zoom}
            onChange={setZoom}
            items={[
              { value: "1", label: "1x" },
              { value: "2", label: "2x" },
              { value: "3", label: "3x" },
              { value: "fit", label: "适应" },
            ]}
          />
          <Chip mono className="!h-6 !text-[11.5px]">
            {image.width} × {image.height}
          </Chip>
          {image.isPortraitSheet && rows > 0 && (
            <Badge size="xs" tone="plum">
              表情表 · 2 列 × {rows} 行（{rows * 2} 个表情）
            </Badge>
          )}
          {image.isPixelArt && (
            <Badge size="xs" tone="mist">
              像素画 · 锐利缩放
            </Badge>
          )}
          {image.sizeBytes != null && <span className="num ml-auto text-[11.5px] text-ink-mute">{formatBytes(image.sizeBytes)}</span>}
        </div>
        <div className="checker scroll-thin flex max-h-[58vh] min-h-[240px] overflow-auto rounded-xl border border-line p-4" data-testid="lightbox-stage">
          <img
            src={image.src}
            alt={image.title}
            draggable={false}
            className={cx("m-auto block shrink-0", image.isPixelArt && "pixelated", !z && "max-h-[52vh] max-w-full object-contain")}
            style={z ? { width: image.width * z, height: image.height * z, maxWidth: "none" } : { width: "auto", height: Math.min(image.height * 4, 2000) }}
          />
        </div>
        {image.relPath && (
          <p className="num truncate rounded-lg bg-canvas px-2.5 py-1.5 text-[11.5px] text-ink-mute select-text" title={image.relPath}>
            {image.relPath}
          </p>
        )}
      </div>
    </Modal>
  );
}

/* ───────────── 懒加载：可见即请求，每批 20 张 ───────────── */

function useLazyPreviewImages(suiteKey: string) {
  const [images, setImages] = useState<Record<string, string>>({});
  const loaded = useRef(new Set<string>());
  const inflight = useRef(new Set<string>());
  const queue = useRef<string[]>([]);
  const running = useRef(false);
  const alive = useRef(true);
  const [failed, setFailed] = useState<unknown>(null);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const pump = useCallback(async () => {
    if (running.current) return;
    running.current = true;
    try {
      while (alive.current && queue.current.length > 0) {
        const batch = queue.current.splice(0, BATCH).filter((id) => !loaded.current.has(id));
        if (batch.length === 0) continue;
        batch.forEach((id) => inflight.current.add(id));
        try {
          const r = await api.readPreviewImages({ suite_key: suiteKey, asset_ids: batch });
          batch.forEach((id) => {
            loaded.current.add(id);
            inflight.current.delete(id);
          });
          if (alive.current) setImages((prev) => ({ ...prev, ...r }));
        } catch (e) {
          batch.forEach((id) => inflight.current.delete(id));
          if (alive.current) setFailed(e);
          break;
        }
      }
    } finally {
      running.current = false;
    }
  }, [suiteKey]);

  const request = useCallback(
    (ids: string[]) => {
      const fresh = ids.filter((id) => !loaded.current.has(id) && !inflight.current.has(id) && !queue.current.includes(id));
      if (fresh.length === 0) return;
      queue.current.push(...fresh);
      void pump();
    },
    [pump],
  );

  return { images, request, failed };
}

/** IntersectionObserver：把进入视口（含 240px 预读）的瓦片合并成一次批量请求。 */
function useVisibilityBatcher(onVisible: (ids: string[]) => void) {
  const cb = useRef(onVisible);
  cb.current = onVisible;
  const pending = useRef(new Set<string>());
  const timer = useRef<number | null>(null);
  const observer = useMemo(
    () =>
      typeof IntersectionObserver === "undefined"
        ? null
        : new IntersectionObserver(
            (entries) => {
              for (const en of entries) {
                const id = (en.target as HTMLElement).dataset.assetId;
                if (en.isIntersecting && id) pending.current.add(id);
              }
              if (pending.current.size > 0 && timer.current == null) {
                timer.current = window.setTimeout(() => {
                  timer.current = null;
                  const ids = [...pending.current];
                  pending.current.clear();
                  cb.current(ids);
                }, 30);
              }
            },
            { rootMargin: "240px 0px" },
          ),
    [],
  );
  useEffect(
    () => () => {
      observer?.disconnect();
      if (timer.current != null) window.clearTimeout(timer.current);
    },
    [observer],
  );
  const observe = useCallback(
    (el: HTMLElement | null) => {
      if (!el) return;
      if (!observer) {
        if (el.dataset.assetId) cb.current([el.dataset.assetId]);
        return;
      }
      observer.observe(el);
      return () => observer.unobserve(el);
    },
    [observer],
  );
  return observe;
}

/* ───────────── 「素材预览」页签 ───────────── */

export function AssetPreviewTab({ suiteKey }: { suiteKey: string }) {
  const [data, setData] = useState<SuitePreviewResponse | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [tick, setTick] = useState(0);
  const [group, setGroup] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [lightbox, setLightbox] = useState<PreviewAssetItem | null>(null);
  const { images, request, failed } = useLazyPreviewImages(suiteKey);
  const observe = useVisibilityBatcher(request);

  useEffect(() => {
    let alive = true;
    setError(null);
    api
      .listSuitePreviewAssets({ suite_key: suiteKey, max_items: MAX_ITEMS })
      .then((r) => alive && setData(r))
      .catch((e) => alive && setError(e));
    return () => {
      alive = false;
    };
  }, [suiteKey, tick]);

  const q = query.trim().toLowerCase();
  const items = useMemo(
    () => (data?.items ?? []).filter((i) => (!group || i.group === group) && (!q || i.label.toLowerCase().includes(q) || i.rel_path.toLowerCase().includes(q))),
    [data, group, q],
  );

  // 灯箱打开的图若还没加载，立即单独请求
  useEffect(() => {
    if (lightbox && !images[lightbox.asset_id]) request([lightbox.asset_id]);
  }, [lightbox, images, request]);

  if (error && !data) return <ErrorState error={error} title="读取素材清单失败" onRetry={() => setTick((t) => t + 1)} className="m-4" />;
  if (!data) return <LoadingBlock rows={4} label="正在扫描 PNG 素材…" />;

  const kind = PREVIEW_KIND[data.preview_kind] ?? { label: data.preview_kind, tone: "stone" as Tone };
  const cover = data.local_cover_data_url ?? data.cover_url;
  const isMap = data.preview_kind === "map_cover";
  const portraitGrid = data.preview_kind === "portrait";
  const lbSrc = lightbox ? images[lightbox.asset_id] : undefined;

  return (
    <div className="space-y-3.5 p-4" data-testid="asset-preview-tab">
      {cover && (
        <div className={cx("relative overflow-hidden rounded-xl border border-line bg-linen shadow-card", isMap ? "h-[210px]" : "h-[150px]")}>
          <img src={cover} alt={`${data.display_name} 封面`} className="size-full object-cover" draggable={false} />
          <div className="absolute inset-x-0 bottom-0 flex items-end justify-between gap-2 bg-gradient-to-t from-[#2b2620]/70 to-transparent px-3.5 pt-8 pb-2.5">
            <p className="truncate text-[13px] font-semibold text-white drop-shadow">{data.display_name}</p>
            <span className="shrink-0 rounded bg-white/85 px-1.5 text-[10.5px] font-semibold text-ink">{data.local_cover_data_url ? "本地预览图" : "Nexus 封面"}</span>
          </div>
        </div>
      )}

      <div className="flex flex-wrap items-center gap-2">
        <Badge tone={kind.tone} icon={<Images className="size-3" />}>
          {kind.label}
        </Badge>
        <span className="num text-[12px] text-ink-mute">
          共 {formatNumber(data.total_png_count)} 张 PNG
          {data.items.length < data.total_png_count && ` · 可预览 ${formatNumber(data.items.length)} 张`}
        </span>
        <SearchBox value={query} onChange={setQuery} placeholder="搜索素材名 / 路径…" className="ml-auto w-[220px]" />
      </div>

      {data.groups.length > 1 && (
        <div className="scroll-thin flex max-h-[76px] flex-wrap gap-1.5 overflow-y-auto" role="tablist" aria-label="素材分组">
          {[{ name: null as string | null, count: data.items.length }, ...data.groups].map((g) => {
            const active = group === g.name;
            return (
              <button
                key={g.name ?? "__all"}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setGroup(g.name)}
                className={cx(
                  "inline-flex h-7 items-center gap-1 rounded-full border px-2.5 text-[12px] font-medium transition-colors",
                  active ? "border-pine bg-pine text-n-on-accent" : "border-line bg-surface text-ink-soft hover:border-line-strong hover:text-ink",
                )}
              >
                {g.name ?? "全部"}
                <span className={cx("num text-[10.5px]", active ? "text-n-on-accent opacity-80" : "text-ink-faint")}>{g.count}</span>
              </button>
            );
          })}
        </div>
      )}

      {failed != null && <ErrorState compact error={failed} title="部分预览图读取失败" />}

      {data.items.length === 0 ? (
        <EmptyState
          icon={<ImageOff className="size-5" />}
          title="这个模组没有可预览的 PNG 素材"
          description="多为纯代码模组或前置框架；美化类模组的贴图会在这里按分组展示"
        />
      ) : items.length === 0 ? (
        <EmptyState icon={<ImageIcon className="size-5" />} title="没有匹配的素材" />
      ) : (
        <div className={cx("grid gap-2.5", portraitGrid ? "grid-cols-5" : "grid-cols-4")}>
          {items.map((it) => (
            <button
              key={it.asset_id}
              ref={observe}
              data-asset-id={it.asset_id}
              type="button"
              onClick={() => setLightbox(it)}
              title={it.rel_path}
              className="group overflow-hidden rounded-xl border border-line bg-surface text-left shadow-card transition-all hover:-translate-y-0.5 hover:border-line-strong hover:shadow-raised"
            >
              <AssetThumb src={images[it.asset_id]} isPortraitSheet={it.is_portrait_sheet} isPixelArt={it.is_pixel_art} alt={it.label} />
              <div className="border-t border-line px-2 py-1.5">
                <p className="truncate text-[11.5px] font-medium text-ink">{it.label}</p>
                <p className="num truncate text-[10px] text-ink-mute">
                  {it.width}×{it.height}
                  {it.is_portrait_sheet ? " · 表情表" : it.is_pixel_art ? " · 像素" : ""}
                </p>
              </div>
            </button>
          ))}
        </div>
      )}

      {lightbox &&
        (lbSrc ? (
          <ImageLightbox
            image={{
              src: lbSrc,
              title: lightbox.label,
              subtitle: `${data.display_name} · ${lightbox.group}`,
              width: lightbox.width,
              height: lightbox.height,
              isPixelArt: lightbox.is_pixel_art,
              isPortraitSheet: lightbox.is_portrait_sheet,
              relPath: lightbox.rel_path,
              sizeBytes: lightbox.size_bytes,
            }}
            onClose={() => setLightbox(null)}
          />
        ) : (
          <Modal open onClose={() => setLightbox(null)} title={lightbox.label}>
            <Spinner label="正在读取原图…" />
          </Modal>
        ))}
    </div>
  );
}
