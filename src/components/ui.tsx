import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { ArrowRight, CircleAlert, LoaderCircle, RefreshCw, Search, X } from "lucide-react";
import { cx } from "../lib/format";
import { errorCode, errorHint, errorMessage } from "../lib/errors";
import type { Tone } from "../lib/labels";

/* ───────────── Button ───────────── */

type Variant = "primary" | "secondary" | "ghost" | "danger" | "danger-ghost" | "amber" | "mist" | "soft";
type Size = "xs" | "sm" | "md" | "lg";

const VARIANT: Record<Variant, string> = {
  primary: "bg-pine text-n-on-accent hover:bg-pine-hover shadow-card disabled:opacity-50",
  secondary:
    "bg-surface text-ink border border-line hover:border-line-strong hover:bg-linen/60 shadow-card disabled:text-ink-faint",
  ghost: "text-ink-soft hover:bg-linen hover:text-ink disabled:text-ink-faint",
  "danger-ghost": "text-clay hover:bg-clay-soft hover:text-clay-ink disabled:text-ink-faint",
  danger: "bg-clay text-n-on-danger hover:brightness-95 shadow-card disabled:opacity-50",
  amber: "bg-amber text-n-on-warn hover:brightness-95 disabled:opacity-50",
  mist: "bg-mist text-n-on-info hover:brightness-95 disabled:opacity-50",
  soft: "bg-pine-soft text-pine border border-pine-line hover:brightness-[0.97] disabled:text-ink-faint disabled:bg-linen",
};

const SIZE: Record<Size, string> = {
  xs: "h-7 px-2.5 text-[12.5px] gap-1 rounded-lg",
  sm: "h-8 px-3 text-[13px] gap-1.5 rounded-[10px]",
  md: "h-10 px-4 text-[14px] gap-2 rounded-[12px]",
  lg: "h-12 px-5 text-[15px] gap-2 rounded-[14px] font-semibold",
};

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  loading?: boolean;
  icon?: ReactNode;
  iconRight?: ReactNode;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = "secondary", size = "md", loading, icon, iconRight, className, children, disabled, type, ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type ?? "button"}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      className={cx(
        "inline-flex shrink-0 items-center justify-center font-semibold whitespace-nowrap transition-all duration-150 select-none active:translate-y-px disabled:active:translate-y-0",
        VARIANT[variant],
        SIZE[size],
        className,
      )}
      {...rest}
    >
      {loading ? <LoaderCircle className="size-[1.1em] animate-spin" /> : icon}
      {children}
      {!loading && iconRight}
    </button>
  );
});

export function IconButton({
  label,
  className,
  children,
  size = "md",
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string; size?: "sm" | "md" }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cx(
        "inline-flex shrink-0 items-center justify-center rounded-[10px] text-ink-mute transition-colors hover:bg-linen hover:text-ink disabled:opacity-40",
        size === "sm" ? "size-8" : "size-9",
        className,
      )}
      {...rest}
    >
      {children}
    </button>
  );
}

/* ───────────── Badge ───────────── */

export const TONE_BADGE: Record<Tone, string> = {
  pine: "bg-pine-soft text-pine border-pine-line",
  amber: "bg-amber-soft text-amber-ink border-amber-line",
  clay: "bg-clay-soft text-clay-ink border-clay-line",
  mist: "bg-mist-soft text-mist border-mist-line",
  stone: "bg-linen text-ink-soft border-line",
  plum: "bg-plum-soft text-plum border-plum-line",
};

export const TONE_DOT: Record<Tone, string> = {
  pine: "bg-pine",
  amber: "bg-amber",
  clay: "bg-clay",
  mist: "bg-mist",
  stone: "bg-ink-faint",
  plum: "bg-plum",
};

export const TONE_TEXT: Record<Tone, string> = {
  pine: "text-pine",
  amber: "text-amber-ink",
  clay: "text-clay",
  mist: "text-mist",
  stone: "text-ink-mute",
  plum: "text-plum",
};

export function Badge({
  tone = "stone",
  dot,
  icon,
  children,
  className,
  title,
  size = "sm",
}: {
  tone?: Tone;
  dot?: boolean;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
  title?: string;
  size?: "xs" | "sm";
}) {
  return (
    <span
      title={title}
      className={cx(
        "inline-flex max-w-full shrink-0 items-center gap-1 rounded-full border font-medium whitespace-nowrap",
        size === "xs" ? "h-[20px] px-2 text-[11.5px]" : "h-[24px] px-2.5 text-[12.5px]",
        TONE_BADGE[tone],
        className,
      )}
    >
      {dot && <span className={cx("size-1.5 shrink-0 rounded-full", TONE_DOT[tone])} />}
      {icon}
      <span className="truncate">{children}</span>
    </span>
  );
}

/* ───────────── Card ───────────── */

export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return <section className={cx("card", className)}>{children}</section>;
}

export function CardHeader({
  title,
  subtitle,
  icon,
  actions,
  className,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  icon?: ReactNode;
  actions?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cx("flex items-center justify-between gap-3 border-b border-line px-4 py-3", className)}>
      <div className="flex min-w-0 items-center gap-2.5">
        {icon && <div className="text-pine">{icon}</div>}
        <div className="min-w-0">
          <h3 className="truncate text-[13.5px] font-semibold text-ink">{title}</h3>
          {subtitle && <p className="mt-0.5 truncate text-[11.5px] text-ink-mute">{subtitle}</p>}
        </div>
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}

/* ───────────── View header (desktop pane title) ───────────── */

export function ViewHeader({
  title,
  description,
  actions,
  icon,
  children,
}: {
  title: string;
  description?: ReactNode;
  actions?: ReactNode;
  icon?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="shrink-0 px-6 pt-1 pb-3">
      <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <div className="flex min-w-0 items-center gap-3">
          {icon && <div className="flex size-10 shrink-0 items-center justify-center rounded-[13px] bg-n-season-soft text-n-season-ink">{icon}</div>}
          <div className="min-w-0">
            <h1 className="truncate text-[24px] leading-tight font-bold tracking-tight text-ink">{title}</h1>
            {description && <p className="mt-0.5 line-clamp-2 text-[13px] text-ink-mute">{description}</p>}
          </div>
        </div>
        {actions && <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">{actions}</div>}
      </div>
      {children && <div className="mt-4">{children}</div>}
    </div>
  );
}

/** 视图标题下的下划线子标签 */
export function SubTabs<T extends string>({
  value,
  onChange,
  items,
}: {
  value: T;
  onChange: (v: T) => void;
  items: { value: T; label: ReactNode; icon?: ReactNode; count?: number; alert?: boolean }[];
}) {
  return (
    <div role="tablist" className="scroll-thin flex max-w-full items-center gap-1 overflow-x-auto rounded-[14px] bg-n-sunk p-1 [width:fit-content]">
      {items.map((it) => {
        const active = it.value === value;
        return (
          <button
            key={it.value}
            role="tab"
            type="button"
            aria-selected={active}
            onClick={() => onChange(it.value)}
            className={cx(
              "inline-flex h-9 shrink-0 items-center gap-1.5 rounded-[10px] px-3.5 text-[13.5px] font-medium whitespace-nowrap transition-colors",
              active ? "bg-surface text-ink shadow-card" : "text-ink-mute hover:text-ink",
            )}
          >
            {it.icon}
            {it.label}
            {it.count !== undefined && (
              <span
                className={cx(
                  "num rounded-full px-1.5 text-[11.5px] leading-[18px]",
                  it.alert ? "bg-clay text-n-on-danger font-semibold" : active ? "bg-pine-soft text-pine" : "bg-linen text-ink-mute",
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

/* ───────────── Spinner / Skeleton ───────────── */

export function Spinner({ className, label }: { className?: string; label?: string }) {
  return (
    <span className={cx("inline-flex items-center gap-2 text-ink-mute", className)}>
      <LoaderCircle className="size-4 animate-spin" />
      {label && <span className="text-[13px]">{label}</span>}
    </span>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cx("animate-pulse rounded-md bg-linen", className)} />;
}

export function LoadingBlock({ rows = 5, label = "正在加载…" }: { rows?: number; label?: string }) {
  return (
    <div className="space-y-3 p-5" aria-busy="true" aria-label={label}>
      {Array.from({ length: rows }).map((_, i) => (
        <div key={i} className="flex items-center gap-3">
          <Skeleton className="size-9 rounded-lg" />
          <div className="flex-1 space-y-2">
            <Skeleton className="h-3 w-1/3" />
            <Skeleton className="h-3 w-2/3" />
          </div>
        </div>
      ))}
    </div>
  );
}

/* ───────────── Progress ───────────── */

const TONE_FILL: Record<Tone, string> = TONE_DOT;

export function ProgressBar({
  value,
  max = 100,
  tone = "pine",
  indeterminate,
  className,
  height = "h-1.5",
}: {
  value?: number | null;
  max?: number | null;
  tone?: Tone;
  indeterminate?: boolean;
  className?: string;
  height?: string;
}) {
  const pct = !indeterminate && value != null && max ? Math.max(0, Math.min(100, (value / max) * 100)) : 100;
  return (
    <div className={cx("w-full overflow-hidden rounded-full bg-linen-deep", height, className)}>
      <div
        className={cx(
          "h-full rounded-full transition-[width] duration-300 ease-out",
          TONE_FILL[tone],
          indeterminate && "stripe-progress opacity-80",
        )}
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

/* ───────────── Empty / Error ───────────── */

export function EmptyState({
  icon,
  title,
  description,
  action,
  className,
}: {
  icon?: ReactNode;
  title: string;
  description?: ReactNode;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cx("flex flex-col items-center justify-center px-6 py-10 text-center", className)}>
      {icon && (
        <div className="mb-3 flex size-11 items-center justify-center rounded-2xl border border-line bg-linen text-ink-mute">
          {icon}
        </div>
      )}
      <p className="text-[13.5px] font-medium text-ink">{title}</p>
      {description && <p className="mt-1 max-w-md text-[12px] text-ink-mute">{description}</p>}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}

export function ErrorState({
  error,
  onRetry,
  title = "这里的内容没读出来",
  compact,
  className,
  fix,
}: {
  error: unknown;
  onRetry?: () => void;
  fix?: { label: string; onClick: () => void };
  title?: string;
  compact?: boolean;
  className?: string;
}) {
  const code = errorCode(error);
  const hint = errorHint(error);
  if (compact) {
    return (
      <div
        className={cx(
          "flex items-center justify-between gap-3 rounded-xl border border-clay-line bg-clay-soft/70 px-4 py-2.5",
          className,
        )}
      >
        <div className="flex min-w-0 items-center gap-2.5 text-[12.5px] text-clay-ink">
          <CircleAlert className="size-4 shrink-0" />
          <span className="truncate">
            <b className="font-semibold">{title}：</b>
            {errorMessage(error)}
          </span>
        </div>
        {onRetry && (
          <Button size="xs" variant="secondary" icon={<RefreshCw className="size-3.5" />} onClick={onRetry}>
            再试一次
          </Button>
        )}
      </div>
    );
  }
  return (
    <div role="alert" className={cx("flex flex-col items-center justify-center px-6 py-14 text-center", className)}>
      <div className="mb-3 flex size-12 items-center justify-center rounded-2xl border border-clay-line bg-clay-soft text-clay">
        <CircleAlert className="size-5" />
      </div>
      <p className="text-[16px] font-semibold text-ink">{title}</p>
      <p className="mt-1.5 max-w-lg text-[13.5px] text-ink-soft">{hint ?? errorMessage(error)}</p>
      <div className="mt-5 flex flex-wrap justify-center gap-2">
        {onRetry && (
          <Button variant="primary" icon={<RefreshCw className="size-4" />} onClick={onRetry}>
            再试一次
          </Button>
        )}
        {fix && (
          <Button variant="secondary" onClick={fix.onClick}>
            {fix.label}
          </Button>
        )}
      </div>
      <details className="mt-4 max-w-lg text-[12px] text-ink-mute">
        <summary className="cursor-pointer select-none">查看详情</summary>
        <p className="mt-1 break-words">{errorMessage(error)}</p>
        {code && <code className="num mt-1 inline-block rounded bg-linen px-1.5 py-0.5 text-[11px]">{code}</code>}
      </details>
    </div>
  );
}

/* ───────────── Toggle ───────────── */

export function Toggle({
  checked,
  onChange,
  disabled,
  label,
  loading,
  tone = "pine",
  size = "md",
  partial,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  label?: string;
  loading?: boolean;
  tone?: "pine" | "amber";
  size?: "sm" | "md";
  partial?: boolean;
}) {
  const on = partial ? "bg-amber" : tone === "amber" ? "bg-amber" : "bg-pine";
  const dims =
    size === "sm"
      ? { w: "h-5 w-9", k: "size-4", t: "translate-x-4", h: "translate-x-2" }
      : { w: "h-6 w-11", k: "size-5", t: "translate-x-5", h: "translate-x-2.5" };
  return (
    <button
      type="button"
      role="switch"
      aria-checked={partial ? "mixed" : checked}
      aria-label={label}
      title={label}
      disabled={disabled || loading}
      onClick={(e) => {
        e.stopPropagation();
        onChange(!checked);
      }}
      className={cx(
        "relative inline-flex shrink-0 items-center rounded-full p-0.5 transition-colors duration-200 disabled:opacity-50",
        dims.w,
        checked || partial ? on : "bg-line-strong/80",
      )}
    >
      <span
        className={cx(
          "flex items-center justify-center rounded-full bg-white shadow-sm transition-transform duration-200",
          dims.k,
          partial ? dims.h : checked ? dims.t : "translate-x-0",
        )}
      >
        {loading && <LoaderCircle className="size-2.5 animate-spin text-ink-mute" />}
      </span>
    </button>
  );
}

/* ───────────── Segmented ───────────── */

export function Segmented<T extends string>({
  value,
  onChange,
  items,
  className,
  size = "md",
}: {
  value: T;
  onChange: (v: T) => void;
  items: { value: T; label: ReactNode; count?: number }[];
  className?: string;
  size?: "sm" | "md";
}) {
  return (
    <div role="tablist" className={cx("inline-flex items-center gap-0.5 rounded-[12px] bg-linen p-1", className)}>
      {items.map((it) => {
        const active = it.value === value;
        return (
          <button
            key={it.value}
            role="tab"
            type="button"
            aria-selected={active}
            onClick={() => onChange(it.value)}
            className={cx(
              "inline-flex items-center gap-1.5 rounded-md font-medium transition-all",
              size === "sm" ? "h-7 px-2.5 text-[12.5px] rounded-lg" : "h-8 px-3 text-[13px] rounded-[9px]",
              active ? "bg-surface text-ink shadow-card" : "text-ink-mute hover:text-ink",
            )}
          >
            {it.label}
            {it.count !== undefined && (
              <span className={cx("num text-[10.5px]", active ? "text-pine" : "text-ink-faint")}>{it.count}</span>
            )}
          </button>
        );
      })}
    </div>
  );
}

/* ───────────── Version jump ───────────── */

export function VersionJump({
  from,
  to,
  tone = "pine",
  className,
}: {
  from: string | null | undefined;
  to: string | null | undefined;
  tone?: Tone;
  className?: string;
}) {
  const changed = !!to && !!from && to !== from;
  return (
    <span className={cx("num inline-flex items-center gap-1 text-[12px]", className)}>
      <span className={changed ? "text-ink-mute" : "text-ink-soft"}>{from || "?"}</span>
      {changed && (
        <>
          <ArrowRight className="size-3 text-ink-faint" />
          <span className={cx("font-semibold", TONE_TEXT[tone])}>{to}</span>
        </>
      )}
    </span>
  );
}

const SOURCE_STYLE: Record<string, { label: string; cls: string }> = {
  nexus: { label: "N 网", cls: "bg-amber-soft text-amber-ink border-amber-line" },
  github: { label: "GitHub", cls: "bg-linen text-ink-soft border-line" },
  moddrop: { label: "ModDrop", cls: "bg-mist-soft text-mist border-mist-line" },
  curseforge: { label: "CurseForge", cls: "bg-clay-soft text-clay-ink border-clay-line" },
  custom: { label: "自定义", cls: "bg-linen text-ink-soft border-line" },
};

export function SourcePill({ source, className }: { source: string | null | undefined; className?: string }) {
  if (!source) return null;
  const key = source.toLowerCase();
  const s = SOURCE_STYLE[key] ?? { label: source, cls: "bg-linen text-ink-soft border-line" };
  return (
    <span
      className={cx(
        "inline-flex h-[20px] shrink-0 items-center rounded-full border px-2 text-[11.5px] font-semibold",
        s.cls,
        className,
      )}
    >
      {s.label}
    </span>
  );
}

/* ───────────── Inputs ───────────── */

export function SearchBox({
  value,
  onChange,
  placeholder = "搜索…",
  className,
  autoFocus,
}: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  className?: string;
  autoFocus?: boolean;
}) {
  return (
    <div className={cx("relative", className)}>
      <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-ink-faint" />
      <input
        value={value}
        autoFocus={autoFocus}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className="field pr-8 pl-8"
        spellCheck={false}
      />
      {value && (
        <button
          type="button"
          aria-label="清空搜索"
          onClick={() => onChange("")}
          className="absolute top-1/2 right-2 -translate-y-1/2 rounded p-0.5 text-ink-faint hover:bg-linen hover:text-ink"
        >
          <X className="size-3.5" />
        </button>
      )}
    </div>
  );
}

export function Field({
  label,
  hint,
  children,
  className,
}: {
  label: ReactNode;
  hint?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <label className={cx("block", className)}>
      <span className="label">{label}</span>
      {children}
      {hint && <span className="mt-1 block text-[11.5px] text-ink-mute">{hint}</span>}
    </label>
  );
}

export function Checkbox({
  checked,
  onChange,
  label,
  tone = "pine",
  disabled,
  className,
  indeterminate,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: ReactNode;
  tone?: "pine" | "clay";
  disabled?: boolean;
  className?: string;
  indeterminate?: boolean;
}) {
  return (
    <label
      className={cx("inline-flex cursor-pointer items-center gap-2 select-none", disabled && "opacity-50", className)}
      onClick={(e) => e.stopPropagation()}
    >
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        ref={(el) => {
          if (el) el.indeterminate = !!indeterminate;
        }}
        onChange={(e) => onChange(e.target.checked)}
        className={cx("size-4 rounded border-line-strong", tone === "clay" ? "accent-clay" : "accent-pine")}
      />
      {label && <span className="text-[13px]">{label}</span>}
    </label>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="num inline-flex h-5 items-center rounded-[5px] border border-line-strong bg-surface px-1.5 text-[11px] font-semibold text-ink-mute">
      {children}
    </kbd>
  );
}

export function Chip({
  children,
  className,
  title,
  mono,
}: {
  children: ReactNode;
  className?: string;
  title?: string;
  mono?: boolean;
}) {
  return (
    <span
      title={title}
      className={cx(
        "inline-flex h-[20px] shrink-0 items-center gap-1 rounded-full bg-linen px-2 text-[11.5px] text-ink-mute",
        mono && "num",
        className,
      )}
    >
      {children}
    </span>
  );
}

export function Stat({
  label,
  value,
  tone,
  hint,
  icon,
  onClick,
  className,
}: {
  label: ReactNode;
  value: ReactNode;
  tone?: Tone;
  hint?: ReactNode;
  icon?: ReactNode;
  onClick?: () => void;
  className?: string;
}) {
  const Comp = onClick ? "button" : "div";
  return (
    <Comp
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={cx(
        "card flex flex-col items-start gap-1 px-4 py-3 text-left",
        onClick && "transition-all hover:-translate-y-px hover:border-line-strong hover:shadow-raised",
        className,
      )}
    >
      <span className="flex items-center gap-1.5 text-[11.5px] font-medium text-ink-mute">
        {icon}
        {label}
      </span>
      <span className={cx("num text-[22px] leading-tight font-semibold", tone ? TONE_TEXT[tone] : "text-ink")}>{value}</span>
      {hint && <span className="text-[11px] text-ink-faint">{hint}</span>}
    </Comp>
  );
}

export function KeyValue({ k, v, mono }: { k: ReactNode; v: ReactNode; mono?: boolean }) {
  return (
    <div className="flex min-w-0 items-baseline justify-between gap-3 py-1 text-[12.5px]">
      <span className="shrink-0 text-ink-mute">{k}</span>
      <span className={cx("min-w-0 truncate text-right text-ink", mono && "num text-[12px]")}>{v}</span>
    </div>
  );
}
