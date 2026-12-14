// 兼容层：新界面早期组件名 → 统一组件系统（src/components/ui.tsx）。新代码请直接从 ui.tsx 引入。
import type { ReactNode } from "react";
import { Badge, Button, Kbd, Segmented, Skeleton, Switch, type ButtonProps, type Tone } from "../components/ui";

export type { Tone };
export const Tag = Badge;
export const NSwitch = Switch;
export { Kbd, Segmented, Skeleton };

export function NBtn({ variant, ...rest }: Omit<ButtonProps, "variant"> & { variant?: "primary" | "secondary" | "ghost" | "danger" | "quiet" }) {
  return <Button variant={variant === "quiet" ? "secondary" : (variant ?? "secondary")} {...rest} />;
}

/** 页面级骨架屏（懒加载页面时显示） */
export function PageSkeleton(): ReactNode {
  return (
    <div className="space-y-5 px-8 pt-[calc(var(--bar-h)+16px)]" aria-busy="true" aria-label="正在加载">
      <Skeleton className="h-8 w-48" />
      <Skeleton className="h-9 w-80" />
      <div className="grid gap-4 lg:grid-cols-2">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} className="h-28 rounded-card" />
        ))}
      </div>
    </div>
  );
}
