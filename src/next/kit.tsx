// 新界面基础控件（随 n-* 令牌自动适配方向 A/B 与深浅色）
import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { cx } from "../lib/format";

export type Tone = "accent" | "warn" | "danger" | "info" | "special" | "neutral" | "season";

const TAG: Record<Tone, string> = {
  accent: "bg-n-accent-soft text-n-accent border-n-accent-line",
  warn: "bg-n-warn-soft text-n-warn-ink border-n-warn-line",
  danger: "bg-n-danger-soft text-n-danger-ink border-n-danger-line",
  info: "bg-n-info-soft text-n-info-ink border-n-info-line",
  special: "bg-n-special-soft text-n-special border-transparent",
  neutral: "bg-n-sunk text-n-text-2 border-n-line",
  season: "bg-n-season-soft text-n-season-ink border-transparent",
};

export function Tag({ tone = "neutral", children, className, title }: { tone?: Tone; children: ReactNode; className?: string; title?: string }) {
  return (
    <span
      title={title}
      className={cx("inline-flex h-[20px] shrink-0 items-center gap-1 rounded-full border px-2 text-[11.5px] leading-none font-medium whitespace-nowrap", TAG[tone], className)}
    >
      {children}
    </span>
  );
}

type BtnVariant = "primary" | "secondary" | "ghost" | "danger" | "quiet";
type BtnSize = "sm" | "md" | "lg" | "xl";

export interface NBtnProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: BtnVariant;
  size?: BtnSize;
  icon?: ReactNode;
  iconRight?: ReactNode;
  loading?: boolean;
}

const BTN_V: Record<BtnVariant, string> = {
  primary: "bg-n-accent text-n-on-accent hover:bg-n-accent-hover shadow-[var(--n-shadow-1)]",
  secondary: "bg-n-surface text-n-text border border-n-line hover:border-n-line-strong hover:bg-n-raised shadow-[var(--n-shadow-1)]",
  ghost: "text-n-text-2 hover:bg-n-sunk hover:text-n-text",
  danger: "bg-n-danger text-white hover:brightness-110",
  quiet: "bg-n-sunk text-n-text hover:bg-n-line",
};
const BTN_S: Record<BtnSize, string> = {
  sm: "h-8 px-3 text-[12.5px] gap-1.5 rounded-[calc(var(--n-radius)-4px)]",
  md: "h-10 px-4 text-[13.5px] gap-2 rounded-[calc(var(--n-radius)-2px)]",
  lg: "h-12 px-5 text-[15px] gap-2 rounded-[var(--n-radius)]",
  xl: "h-14 px-7 text-[17px] gap-2.5 rounded-[var(--n-radius)]",
};

export const NBtn = forwardRef<HTMLButtonElement, NBtnProps>(function NBtn(
  { variant = "secondary", size = "md", icon, iconRight, loading, className, children, disabled, ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type="button"
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      className={cx(
        "inline-flex shrink-0 items-center justify-center font-semibold whitespace-nowrap transition-[background,border-color,color,filter,transform] duration-150 active:translate-y-px disabled:cursor-not-allowed disabled:opacity-55",
        BTN_V[variant],
        BTN_S[size],
        className,
      )}
      {...rest}
    >
      {loading ? <span className="size-4 animate-spin rounded-full border-2 border-current border-r-transparent" aria-hidden /> : icon}
      {children}
      {iconRight}
    </button>
  );
});

export function NSwitch({
  checked,
  onChange,
  label,
  partial,
  busy,
  disabled,
  size = "md",
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  partial?: boolean;
  busy?: boolean;
  disabled?: boolean;
  size?: "sm" | "md";
}) {
  const w = size === "sm" ? "w-9 h-5" : "w-11 h-6";
  const k = size === "sm" ? "size-4" : "size-5";
  const on = checked || partial;
  return (
    <button
      type="button"
      role="switch"
      aria-checked={partial ? "mixed" : checked}
      aria-label={label}
      title={label}
      disabled={disabled || busy}
      onClick={(e) => {
        e.stopPropagation();
        onChange(!checked);
      }}
      className={cx(
        "relative inline-flex shrink-0 items-center rounded-full border transition-colors duration-200 disabled:cursor-not-allowed disabled:opacity-50",
        w,
        on ? (partial ? "border-n-warn bg-n-warn" : "border-n-accent bg-n-accent") : "border-n-line-strong bg-n-sunk",
      )}
    >
      <span
        className={cx(
          "absolute top-1/2 left-[2px] -translate-y-1/2 rounded-full bg-white shadow-[0_1px_2px_rgba(0,0,0,0.3)] transition-transform duration-200",
          k,
          on && (size === "sm" ? "translate-x-4" : "translate-x-5"),
        )}
      >
        {busy && <span className="absolute inset-[3px] animate-spin rounded-full border-2 border-n-accent border-r-transparent" />}
      </span>
    </button>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-5 min-w-5 items-center justify-center rounded-[5px] border border-n-line-strong bg-n-surface px-1 font-sans text-[11px] font-semibold text-n-text-3">
      {children}
    </kbd>
  );
}

export function Segmented<T extends string>({
  value,
  onChange,
  items,
  className,
  ariaLabel,
}: {
  value: T;
  onChange: (v: T) => void;
  items: { value: T; label: ReactNode; count?: number; tone?: Tone }[];
  className?: string;
  ariaLabel: string;
}) {
  return (
    <div role="tablist" aria-label={ariaLabel} className={cx("inline-flex items-center gap-1 rounded-[var(--n-radius)] bg-n-sunk p-1", className)}>
      {items.map((it) => {
        const active = it.value === value;
        return (
          <button
            key={it.value}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChange(it.value)}
            className={cx(
              "inline-flex h-8 items-center gap-1.5 rounded-[calc(var(--n-radius)-4px)] px-3 text-[13px] font-medium whitespace-nowrap transition-colors",
              active ? "bg-n-surface text-n-text shadow-[var(--n-shadow-1)]" : "text-n-text-3 hover:text-n-text",
            )}
          >
            {it.label}
            {it.count != null && (
              <span
                className={cx(
                  "num text-[11.5px]",
                  it.tone === "danger" && it.count > 0 ? "font-semibold text-n-danger" : it.tone === "info" && it.count > 0 ? "text-n-info" : "text-n-text-3",
                )}
              >
                {it.count}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <span aria-hidden className={cx("block animate-pulse rounded-md bg-n-sunk", className)} />;
}

/** 页面级骨架屏（懒加载页面时显示） */
export function PageSkeleton() {
  return (
    <div className="space-y-5 px-6 py-2" aria-busy="true" aria-label="正在加载">
      <Skeleton className="h-8 w-48" />
      <Skeleton className="h-10 w-80" />
      <div className="grid gap-3 lg:grid-cols-2">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} className="h-28 rounded-[var(--n-radius)]" />
        ))}
      </div>
    </div>
  );
}
