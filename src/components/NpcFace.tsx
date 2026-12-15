// 角色头像 / 立绘：立绘表（2 列 × N 行表情）取左上角默认正面表情；其它图等比放进方框。
// 图片按需懒加载（src/lib/npc-images.ts），加载中显示骨架，读不出来显示名字首字。
import { ImageOff } from "lucide-react";
import { cx } from "../lib/format";
import { useNpcImage, type NpcImageRef } from "../lib/npc-images";
import { PortraitCrop } from "./AssetPreviewTab";
import { Skeleton } from "./ui";

export interface NpcFaceRef extends NpcImageRef {
  is_portrait_sheet: boolean;
  is_pixel_art: boolean;
}

export function NpcFace({
  image,
  name,
  className,
  full,
  dim,
}: {
  image: NpcFaceRef | null | undefined;
  name: string;
  className?: string;
  /** true：整张图等比显示（不裁头像） */
  full?: boolean;
  /** 已停用：灰一点 */
  dim?: boolean;
}) {
  const src = useNpcImage(image);
  const box = cx("relative block aspect-square w-full overflow-hidden", dim && "opacity-45 grayscale", className);
  if (src === undefined) return <Skeleton className={cx(box, "rounded-none")} />;
  if (!src || !image)
    return (
      <span className={cx(box, "grid place-items-center bg-fill-2 text-ink-4")} role="img" aria-label={`${name}（没有立绘）`}>
        {image ? <ImageOff className="size-6" /> : <span className="text-title2 font-semibold">{[...name][0] ?? "?"}</span>}
      </span>
    );
  if (image.is_portrait_sheet && !full)
    return (
      <span className={box}>
        <PortraitCrop src={src} pixel={image.is_pixel_art} className="size-full" />
      </span>
    );
  return (
    <span className={cx(box, "flex items-center justify-center")}>
      <img src={src} alt={name} draggable={false} className={cx("max-h-full max-w-full object-contain", image.is_pixel_art && "pixelated")} />
    </span>
  );
}

/** 拿到当前已加载的图片地址（灯箱要用整张图） */
export { useNpcImage };
