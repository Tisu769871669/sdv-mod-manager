// ═════════════════════════════════════════════════════════════
//  基础组件系统：所有页面只用这里（+ overlays.tsx 的弹层 + ModAvatar 的 Cover）
//  只引用设计令牌（src/styles/tokens.css），不写死色值和阴影。
// ═════════════════════════════════════════════════════════════
import { forwardRef, useEffect, useId, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type InputHTMLAttributes, type KeyboardEvent as ReactKeyboardEvent, type ReactElement, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from "react";
import { ArrowRight, Check, ChevronRight, CircleAlert, LoaderCircle, Minus, RefreshCw, Search, X } from "lucide-react";
import { createPortal } from "react-dom";
import { cx, textTitle } from "../lib/format";
import { errorCode, errorHint, errorMessage } from "../lib/errors";

/** 语义色调：中性 / 强调 / 危险 / 警告 / 成功。状态色只用在真正需要用户处理的地方。 */
export type Tone = "neutral" | "accent" | "danger" | "warning" | "success";
type CoreTone = Tone;
export const coreTone = (t: Tone | undefined): Tone => t ?? "neutral";

/* ───────────── Button ───────────── */

export type ButtonVariant = "primary" | "secondary" | "tinted" | "ghost" | "danger" | "danger-ghost" | "link";
type Size = "xs" | "sm" | "md" | "lg" | "xl";

const VARIANT: Record<ButtonVariant, string> = {
  primary: "bg-accent text-on-accent hover:bg-accent-hover shadow-btn",
  secondary: "bg-fill-2 text-ink hover:bg-fill-3",
  tinted: "bg-accent-soft text-accent-ink hover:brightness-[0.97]",
  ghost: "text-ink-2 hover:bg-fill hover:text-ink",
  danger: "bg-danger text-on-accent hover:brightness-110",
  "danger-ghost": "text-danger hover:bg-danger-soft",
  link: "!h-auto !px-0 text-accent-ink hover:underline underline-offset-2",
};

const SIZE: Record<Size, string> = {
  xs: "h-7 px-2.5 text-caption gap-1 rounded-sm",
  sm: "h-8 px-3 text-footnote gap-1.5 rounded-ctl",
  md: "h-9 px-3.5 text-callout gap-1.5 rounded-ctl",
  lg: "h-11 px-5 text-body gap-2 rounded-ctl",
  xl: "h-13 px-7 text-title3 gap-2.5 rounded-card",
};

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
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
        "press inline-flex shrink-0 items-center justify-center font-medium whitespace-nowrap transition-[background-color,color,filter,box-shadow,transform] duration-150 select-none disabled:pointer-events-none disabled:opacity-45 [&_svg]:shrink-0",
        VARIANT[variant],
        SIZE[size],
        className,
      )}
      {...rest}
    >
      {loading ? <LoaderCircle className="size-[1.05em] animate-spin" /> : icon}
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
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string; size?: "sm" | "md" | "lg" }) {
  return (
    <Tooltip label={label}>
      <button
        type="button"
        aria-label={label}
        className={cx(
          "press inline-flex shrink-0 items-center justify-center rounded-ctl text-ink-3 transition-colors duration-150 hover:bg-fill-2 hover:text-ink disabled:pointer-events-none disabled:opacity-40",
          size === "sm" ? "size-8" : size === "lg" ? "size-10" : "size-9",
          className,
        )}
        {...rest}
      >
        {children}
      </button>
    </Tooltip>
  );
}

/* ───────────── Badge：纯文字 + 极淡描边 ───────────── */

const BADGE_TONE: Record<CoreTone, string> = {
  neutral: "text-ink-3 ring-sep-strong",
  accent: "text-accent-ink ring-[color-mix(in_srgb,var(--c-accent-ink)_32%,transparent)]",
  danger: "text-danger ring-[color-mix(in_srgb,var(--c-danger)_35%,transparent)]",
  warning: "text-warning ring-[color-mix(in_srgb,var(--c-warning)_35%,transparent)]",
  success: "text-success ring-[color-mix(in_srgb,var(--c-success)_35%,transparent)]",
};
const TEXT_TONE: Record<CoreTone, string> = { neutral: "text-ink-3", accent: "text-accent-ink", danger: "text-danger", warning: "text-warning", success: "text-success" };
const DOT_TONE: Record<CoreTone, string> = { neutral: "bg-ink-4", accent: "bg-accent", danger: "bg-danger", warning: "bg-warning", success: "bg-success" };
export const TONE_BADGE = BADGE_TONE;
export const TONE_TEXT = TEXT_TONE;
export const TONE_DOT = DOT_TONE;

export function Badge({
  tone = "neutral",
  dot,
  icon,
  children,
  className,
  title,
  size = "sm",
  plain,
}: {
  tone?: Tone;
  dot?: boolean;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
  title?: string;
  size?: "xs" | "sm";
  /** 不要描边，纯文字 */
  plain?: boolean;
}) {
  const t = coreTone(tone);
  return (
    <span
      title={title}
      className={cx(
        "inline-flex max-w-full min-w-0 shrink-0 items-center gap-1 rounded-full text-caption font-medium whitespace-nowrap [&_svg]:size-3",
        plain ? TEXT_TONE[t] : cx("ring-1 ring-inset", BADGE_TONE[t], size === "xs" ? "h-[20px] px-2" : "h-[22px] px-2.5"),
        className,
      )}
    >
      {dot && <span className={cx("size-1.5 shrink-0 rounded-full", DOT_TONE[t])} />}
      {icon}
      <span className="truncate">{children}</span>
    </span>
  );
}

/* ───────────── Card / ListRow ───────────── */

export function Card({ className, children, interactive }: { className?: string; children: ReactNode; interactive?: boolean }) {
  return <section className={cx("card", interactive && "lift", className)}>{children}</section>;
}

export function CardHeader({ title, subtitle, icon, actions, className }: { title: ReactNode; subtitle?: ReactNode; icon?: ReactNode; actions?: ReactNode; className?: string }) {
  return (
    <div className={cx("flex items-center justify-between gap-3 px-5 pt-4 pb-3", className)}>
      <div className="flex min-w-0 items-center gap-2.5">
        {icon && <div className="text-ink-3 [&_svg]:size-4">{icon}</div>}
        <div className="min-w-0">
          <h3 className="truncate text-title3 text-ink" title={textTitle(title)}>{title}</h3>
          {subtitle && <p className="mt-0.5 truncate text-footnote text-ink-3" title={textTitle(subtitle)}>{subtitle}</p>}
        </div>
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
    </div>
  );
}

/** 列表行：前导 / 标题 / 副标题 / 尾部；行间用发丝线分隔 */
export function ListRow({
  leading,
  title,
  subtitle,
  trailing,
  onClick,
  className,
  selected,
}: {
  leading?: ReactNode;
  title: ReactNode;
  subtitle?: ReactNode;
  trailing?: ReactNode;
  onClick?: () => void;
  className?: string;
  selected?: boolean;
}) {
  const body = (
    <>
      {leading && <span className="shrink-0">{leading}</span>}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-callout font-medium text-ink" title={textTitle(title)}>{title}</span>
        {subtitle && <span className="mt-0.5 block truncate text-footnote text-ink-3" title={textTitle(subtitle)}>{subtitle}</span>}
      </span>
      {trailing && <span className="flex shrink-0 items-center gap-2">{trailing}</span>}
      {onClick && !trailing && <ChevronRight className="size-4 shrink-0 text-ink-4" />}
    </>
  );
  const cls = cx(
    "relative flex w-full items-center gap-3 px-4 py-2.5 text-left transition-colors duration-150 after:absolute after:right-0 after:bottom-0 after:left-4 after:h-px after:bg-sep last:after:hidden",
    onClick && "hover:bg-fill",
    selected && "bg-accent-soft",
    className,
  );
  return onClick ? (
    <button type="button" className={cls} onClick={onClick}>
      {body}
    </button>
  ) : (
    <div className={cls}>{body}</div>
  );
}

/* ───────────── 页面标题 ───────────── */

export function ViewHeader({ title, description, actions, children }: { title: string; description?: ReactNode; actions?: ReactNode; icon?: ReactNode; children?: ReactNode }) {
  return (
    <div className="shrink-0 px-8 pt-[calc(var(--bar-h)+12px)] pb-4">
      <div className="flex flex-wrap items-end justify-between gap-x-4 gap-y-2">
        <div className="min-w-0">
          <h1 className="truncate text-title1 text-ink">{title}</h1>
          {description && <p className="mt-1 line-clamp-2 max-w-[760px] text-footnote text-ink-3">{description}</p>}
        </div>
        {actions && <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">{actions}</div>}
      </div>
      {children && <div className="mt-5">{children}</div>}
    </div>
  );
}

/* ───────────── Segmented / Tabs ───────────── */

function rovingKeys(e: ReactKeyboardEvent<HTMLDivElement>) {
  if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
  const tabs = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("[role=tab]:not([disabled])")];
  const i = tabs.indexOf(document.activeElement as HTMLButtonElement);
  if (i < 0) return;
  e.preventDefault();
  const n = tabs[(i + (e.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length];
  n.focus();
  n.click();
}

export function Segmented<T extends string>({
  value,
  onChange,
  items,
  className,
  size = "md",
  ariaLabel,
}: {
  value: T;
  onChange: (v: T) => void;
  items: { value: T; label: ReactNode; count?: number; icon?: ReactNode; alert?: boolean; tone?: Tone }[];
  className?: string;
  size?: "sm" | "md";
  ariaLabel?: string;
}) {
  return (
    <div role="tablist" aria-label={ariaLabel} onKeyDown={rovingKeys} className={cx("scroll-thin inline-flex max-w-full items-center gap-0.5 overflow-x-auto rounded-ctl bg-fill-2 p-[3px]", className)}>
      {items.map((it) => {
        const active = it.value === value;
        const t = coreTone(it.tone);
        return (
          <button
            key={it.value}
            role="tab"
            type="button"
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            onClick={() => onChange(it.value)}
            className={cx(
              "inline-flex shrink-0 items-center gap-1.5 rounded-sm font-medium whitespace-nowrap transition-[background-color,color,box-shadow] duration-200 [&_svg]:size-3.5",
              size === "sm" ? "h-7 px-2.5 text-caption" : "h-8 px-3 text-footnote",
              active ? "bg-thumb text-ink shadow-card" : "text-ink-3 hover:text-ink",
            )}
          >
            {it.icon}
            {it.label}
            {it.count !== undefined && <Num value={it.count} className={cx("text-caption", it.alert || (t === "danger" && it.count > 0) ? "text-danger" : active ? "text-ink-3" : "text-ink-4")} />}
          </button>
        );
      })}
    </div>
  );
}
export const Tabs = Segmented;

/* ───────────── Spinner / Skeleton / Progress ───────────── */

export function Spinner({ className, label }: { className?: string; label?: string }) {
  return (
    <span className={cx("inline-flex items-center gap-2 text-ink-3", className)} role="status">
      <LoaderCircle className="size-4 animate-spin" />
      {label && <span className="text-footnote">{label}</span>}
    </span>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <span aria-hidden className={cx("block animate-pulse rounded-sm bg-fill-2", className)} />;
}

/** 页面级骨架屏（懒加载页面时显示） */
export function PageSkeleton() {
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

export function LoadingBlock({ rows = 5, label = "正在加载…" }: { rows?: number; label?: string }) {
  return (
    <div className="space-y-4 px-8 py-5" aria-busy="true" aria-label={label}>
      {Array.from({ length: rows }).map((_, i) => (
        <div key={i} className="flex items-center gap-3">
          <Skeleton className="size-10 rounded-ctl" />
          <div className="flex-1 space-y-2">
            <Skeleton className="h-3 w-1/3" />
            <Skeleton className="h-3 w-2/3" />
          </div>
        </div>
      ))}
    </div>
  );
}

export function ProgressBar({
  value,
  max = 100,
  tone = "accent",
  indeterminate,
  className,
  height = "h-1",
  label,
}: {
  value?: number | null;
  max?: number | null;
  tone?: Tone;
  indeterminate?: boolean;
  className?: string;
  height?: string;
  label?: string;
}) {
  const pct = !indeterminate && value != null && max ? Math.max(0, Math.min(100, (value / max) * 100)) : 100;
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuenow={indeterminate ? undefined : Math.round(pct)}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cx("w-full overflow-hidden rounded-full bg-fill-2", height, className)}
    >
      <div className={cx("h-full rounded-full transition-[width] duration-300", DOT_TONE[coreTone(tone)], indeterminate && "stripe-progress opacity-80")} style={{ width: `${pct}%` }} />
    </div>
  );
}
export const Progress = ProgressBar;

/* ───────────── Empty / Error ───────────── */

export function EmptyState({ icon, title, description, action, className }: { icon?: ReactNode; title: string; description?: ReactNode; action?: ReactNode; className?: string }) {
  return (
    <div className={cx("flex flex-col items-center justify-center px-6 py-12 text-center", className)}>
      {icon && <div className="mb-4 flex size-12 items-center justify-center rounded-full bg-fill-2 text-ink-3 [&_svg]:size-5">{icon}</div>}
      <p className="text-title3 text-ink">{title}</p>
      {description && <p className="mt-1.5 max-w-md text-footnote text-ink-3">{description}</p>}
      {action && <div className="mt-5">{action}</div>}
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
  title?: string;
  compact?: boolean;
  className?: string;
  fix?: { label: string; onClick: () => void };
}) {
  const code = errorCode(error);
  const hint = errorHint(error);
  if (compact) {
    return (
      <div role="alert" className={cx("flex items-center justify-between gap-3 rounded-card bg-danger-soft px-4 py-2.5", className)}>
        <div className="flex min-w-0 items-center gap-2.5 text-footnote text-danger">
          <CircleAlert className="size-4 shrink-0" />
          <span className="truncate">
            <b className="font-medium">{title}：</b>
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
      <div className="mb-4 flex size-12 items-center justify-center rounded-full bg-danger-soft text-danger">
        <CircleAlert className="size-5" />
      </div>
      <p className="text-title3 text-ink">{title}</p>
      <p className="mt-1.5 max-w-lg text-footnote text-ink-2">{hint ?? errorMessage(error)}</p>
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
      <details className="mt-4 max-w-lg text-caption text-ink-3">
        <summary className="cursor-pointer select-none">查看详情</summary>
        <p className="mt-1 break-words">{errorMessage(error)}</p>
        {code && <code className="mono mt-1 inline-block rounded-xs bg-fill px-1.5 py-0.5">{code}</code>}
      </details>
    </div>
  );
}

/* ───────────── Switch（iOS 式，单一强调色，部分启用 = 混合态） ───────────── */

export function Switch({
  checked,
  onChange,
  disabled,
  label,
  loading,
  size = "md",
  partial,
  busy,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  label?: string;
  loading?: boolean;
  busy?: boolean;
  size?: "sm" | "md";
  partial?: boolean;
}) {
  const sm = size === "sm";
  const wait = loading || busy;
  return (
    <button
      type="button"
      role="switch"
      aria-checked={partial ? "mixed" : checked}
      aria-label={label}
      title={partial ? `${label ?? ""}（部分组件已启用）` : label}
      disabled={disabled || wait}
      onClick={(e) => {
        e.stopPropagation();
        onChange(!checked);
      }}
      className={cx(
        "group/sw relative inline-flex shrink-0 items-center rounded-full transition-[background-color] duration-200 disabled:cursor-not-allowed disabled:opacity-45",
        sm ? "h-5 w-[34px]" : "h-6 w-10",
        checked && !partial ? "bg-accent" : partial ? "bg-[color-mix(in_srgb,var(--c-accent)_45%,var(--c-fill-3))]" : "bg-fill-3",
      )}
    >
      <span
        className={cx(
          "absolute top-[2px] left-[2px] flex items-center justify-center rounded-full bg-knob shadow-knob transition-transform duration-300 ease-[var(--ease-spring)]",
          sm ? "size-4" : "size-5",
          partial ? (sm ? "translate-x-[7px]" : "translate-x-2") : checked ? (sm ? "translate-x-[14px]" : "translate-x-4") : "translate-x-0",
        )}
      >
        {wait ? <LoaderCircle className="size-2.5 animate-spin text-ink-3" /> : partial ? <Minus className="size-2.5 text-accent" style={{ strokeWidth: 3 }} /> : null}
      </span>
    </button>
  );
}

/* ───────────── Checkbox ───────────── */

export function Checkbox({
  checked,
  onChange,
  label,
  disabled,
  className,
  indeterminate,
  ariaLabel,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: ReactNode;
  disabled?: boolean;
  className?: string;
  indeterminate?: boolean;
  ariaLabel?: string;
}) {
  return (
    <label className={cx("inline-flex cursor-pointer items-center gap-2.5 select-none", disabled && "opacity-45", className)} onClick={(e) => e.stopPropagation()}>
      <CheckboxBox checked={checked} onChange={onChange} disabled={disabled} indeterminate={indeterminate} ariaLabel={ariaLabel} />
      {label && <span className="text-callout text-ink-2">{label}</span>}
    </label>
  );
}

/** 裸复选框（无文字），用于列表行 */
export function CheckboxBox({
  checked,
  onChange,
  disabled,
  indeterminate,
  ariaLabel,
  className,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  indeterminate?: boolean;
  ariaLabel?: string;
  className?: string;
}) {
  return (
    <span className={cx("relative inline-flex size-[18px] shrink-0", className)}>
      <input
        type="checkbox"
        aria-label={ariaLabel}
        checked={checked}
        disabled={disabled}
        ref={(el) => {
          if (el) el.indeterminate = !!indeterminate;
        }}
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => onChange(e.target.checked)}
        className="peer size-full cursor-pointer appearance-none rounded-xs bg-surface shadow-field transition-colors duration-150 checked:bg-accent checked:shadow-none indeterminate:bg-accent indeterminate:shadow-none"
      />
      <Check className="pointer-events-none absolute inset-[2px] size-[14px] text-on-accent opacity-0 peer-checked:opacity-100" style={{ strokeWidth: 3 }} />
      {indeterminate && <Minus className="pointer-events-none absolute inset-[2px] size-[14px] text-on-accent" style={{ strokeWidth: 3 }} />}
    </span>
  );
}

/* ───────────── Radio / RadioRow（单选列表项） ───────────── */

export function Radio({ checked, className }: { checked: boolean; className?: string }) {
  return (
    <span aria-hidden className={cx("flex size-[18px] shrink-0 items-center justify-center rounded-full transition-colors duration-150", checked ? "bg-accent" : "bg-surface shadow-field", className)}>
      <span className={cx("size-1.5 rounded-full bg-knob transition-transform duration-200 ease-[var(--ease-spring)]", checked ? "scale-100" : "scale-0")} />
    </span>
  );
}

export function RadioRow({ checked, onSelect, disabled, children, className }: { checked: boolean; onSelect: () => void; disabled?: boolean; children: ReactNode; className?: string }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      disabled={disabled}
      onClick={onSelect}
      className={cx(
        "flex w-full items-start gap-3 rounded-ctl px-3.5 py-2.5 text-left transition-colors duration-150 disabled:opacity-50",
        checked ? "bg-accent-soft ring-1 ring-accent" : "bg-fill hover:bg-fill-2",
        className,
      )}
    >
      <Radio checked={checked} className="mt-0.5" />
      <span className="min-w-0 flex-1">{children}</span>
    </button>
  );
}

/* ───────────── Inputs ───────────── */

type FieldSize = "sm" | "md";
const FIELD_SIZE: Record<FieldSize, string> = { sm: "!h-8 text-footnote", md: "" };
interface FieldExtras {
  /** 尺寸：sm 用在工具条和表格行里 */
  fieldSize?: FieldSize;
  /** 有未保存的修改（显示强调色描边） */
  modified?: boolean;
  /** 路径、网址、版本号：等宽数字 */
  mono?: boolean;
}

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement> & FieldExtras>(function Input({ className, fieldSize = "md", modified, mono, ...rest }, ref) {
  return <input ref={ref} data-modified={modified || undefined} className={cx("field", FIELD_SIZE[fieldSize], mono && "num", className)} spellCheck={mono ? false : undefined} {...rest} />;
});

export const Select = forwardRef<HTMLSelectElement, SelectHTMLAttributes<HTMLSelectElement> & FieldExtras>(function Select({ className, fieldSize = "md", modified, mono, children, ...rest }, ref) {
  return (
    <select ref={ref} data-modified={modified || undefined} className={cx("field", FIELD_SIZE[fieldSize], mono && "num", className)} {...rest}>
      {children}
    </select>
  );
});

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement> & FieldExtras>(function Textarea({ className, modified, mono, ...rest }, ref) {
  return <textarea ref={ref} data-modified={modified || undefined} className={cx("field resize-none", mono && "num", className)} spellCheck={mono ? false : undefined} {...rest} />;
});

export const SearchBox = forwardRef<
  HTMLInputElement,
  {
    value: string;
    onChange: (v: string) => void;
    placeholder?: string;
    className?: string;
    autoFocus?: boolean;
    ariaLabel?: string;
    size?: "md" | "lg";
    inputProps?: InputHTMLAttributes<HTMLInputElement> & Record<`data-${string}`, string>;
  }
>(function SearchBox({ value, onChange, placeholder = "搜索…", className, autoFocus, ariaLabel, size = "md", inputProps }, ref) {
  return (
    <div className={cx("relative", className)}>
      <Search className={cx("pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-ink-3", size === "lg" ? "size-[18px]" : "size-4")} />
      <input
        ref={ref}
        value={value}
        autoFocus={autoFocus}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && value && (e.stopPropagation(), onChange(""))}
        placeholder={placeholder}
        aria-label={ariaLabel ?? placeholder}
        className={cx("field pr-9", size === "lg" ? "h-10 rounded-ctl pl-10 text-callout" : "pl-9")}
        spellCheck={false}
        {...inputProps}
      />
      {value && (
        <button
          type="button"
          aria-label="清空搜索"
          onClick={() => onChange("")}
          className="absolute top-1/2 right-2.5 grid size-[18px] -translate-y-1/2 place-items-center rounded-full bg-fill-3 text-ink-2 hover:text-ink"
        >
          <X className="size-3" />
        </button>
      )}
    </div>
  );
});

export function Field({ label, hint, children, className }: { label: ReactNode; hint?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <label className={cx("block", className)}>
      <span className="label">{label}</span>
      {children}
      {hint && <span className="mt-1.5 block text-caption text-ink-3">{hint}</span>}
    </label>
  );
}

/* ───────────── Tooltip（悬停 0.5s / 键盘聚焦立即出现；挂到 body 上用 fixed 定位，不会被滚动区或 overflow 裁切） ───────────── */

export type TooltipSide = "top" | "bottom" | "left" | "right";
const TIP_GAP = 8;
const TIP_MARGIN = 8;

/** 根据触发元素和提示框尺寸算出 fixed 坐标：放不下时翻到对侧，并始终夹在视口内 */
function placeTip(a: DOMRect, w: number, h: number, side: TooltipSide): { left: number; top: number; side: TooltipSide } {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  let s = side;
  if (s === "bottom" && a.bottom + TIP_GAP + h > vh - TIP_MARGIN && a.top - TIP_GAP - h >= TIP_MARGIN) s = "top";
  else if (s === "top" && a.top - TIP_GAP - h < TIP_MARGIN && a.bottom + TIP_GAP + h <= vh - TIP_MARGIN) s = "bottom";
  else if (s === "right" && a.right + TIP_GAP + w > vw - TIP_MARGIN && a.left - TIP_GAP - w >= TIP_MARGIN) s = "left";
  else if (s === "left" && a.left - TIP_GAP - w < TIP_MARGIN && a.right + TIP_GAP + w <= vw - TIP_MARGIN) s = "right";
  let left = s === "right" ? a.right + TIP_GAP : s === "left" ? a.left - TIP_GAP - w : a.left + a.width / 2 - w / 2;
  let top = s === "bottom" ? a.bottom + TIP_GAP : s === "top" ? a.top - TIP_GAP - h : a.top + a.height / 2 - h / 2;
  left = Math.max(TIP_MARGIN, Math.min(left, vw - TIP_MARGIN - w));
  top = Math.max(TIP_MARGIN, Math.min(top, vh - TIP_MARGIN - h));
  return { left, top, side: s };
}

const TIP_ORIGIN: Record<TooltipSide, string> = { top: "origin-bottom", bottom: "origin-top", left: "origin-right", right: "origin-left" };

export function Tooltip({
  label,
  children,
  side = "bottom",
  className = "inline-flex",
}: {
  label: ReactNode;
  children: ReactElement;
  /** 弹出方向；空间不够时自动翻到对侧 */
  side?: TooltipSide;
  /** 包裹层的类名（默认 inline-flex）；要让触发元素占满一行时传 "flex w-full" 之类 */
  className?: string;
}) {
  const anchorRef = useRef<HTMLSpanElement>(null);
  const tipRef = useRef<HTMLSpanElement>(null);
  const timer = useRef(0);
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<{ left: number; top: number; side: TooltipSide } | null>(null);
  const id = useId();

  const hide = () => {
    window.clearTimeout(timer.current);
    setOpen(false);
    setPos(null);
  };
  const show = (delay: number) => {
    window.clearTimeout(timer.current);
    if (delay) timer.current = window.setTimeout(() => setOpen(true), delay);
    else setOpen(true);
  };

  useLayoutEffect(() => {
    if (!open) return;
    const place = () => {
      const a = anchorRef.current;
      const t = tipRef.current;
      if (!a || !t) return;
      const target = (a.firstElementChild as HTMLElement | null) ?? a;
      setPos(placeTip(target.getBoundingClientRect(), t.offsetWidth, t.offsetHeight, side));
    };
    place();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && hide();
    // 滚动 / 缩放时触发元素会移动，直接收起
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, side, label]);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  return (
    <span
      ref={anchorRef}
      className={cx("relative", className)}
      aria-describedby={open ? id : undefined}
      onPointerEnter={(e) => e.pointerType !== "touch" && show(500)}
      onPointerLeave={hide}
      onPointerDown={hide}
      onFocus={(e) => {
        if ((e.target as HTMLElement).matches?.(":focus-visible")) show(0);
      }}
      onBlur={hide}
    >
      {children}
      {open &&
        createPortal(
          <span
            ref={tipRef}
            id={id}
            role="tooltip"
            style={pos ? { left: pos.left, top: pos.top } : { left: 0, top: 0, visibility: "hidden" }}
            className={cx(
              "material-float pointer-events-none fixed z-[95] w-max max-w-[240px] animate-tip-in rounded-sm px-2.5 py-1 text-caption break-words text-ink shadow-float",
              TIP_ORIGIN[pos?.side ?? side],
            )}
          >
            {label}
          </span>,
          document.body,
        )}
    </span>
  );
}

/* ───────────── Menu（放在 Popover 内；方向键可走） ───────────── */

export function Menu({ children, label, className }: { children: ReactNode; label?: string; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  return (
    <div
      ref={ref}
      role="menu"
      aria-label={label}
      className={cx("p-1.5", className)}
      onKeyDown={(e) => {
        if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
        const items = [...(ref.current?.querySelectorAll<HTMLElement>("[role=menuitem]:not([disabled])") ?? [])];
        const i = items.indexOf(document.activeElement as HTMLElement);
        e.preventDefault();
        items[(i + (e.key === "ArrowDown" ? 1 : items.length - 1) + items.length) % items.length]?.focus();
      }}
    >
      {children}
    </div>
  );
}

export function MenuItem({
  icon,
  children,
  hint,
  onClick,
  disabled,
  danger,
  selected,
  trailing,
}: {
  icon?: ReactNode;
  children: ReactNode;
  hint?: ReactNode;
  onClick?: () => void;
  disabled?: boolean;
  danger?: boolean;
  selected?: boolean;
  trailing?: ReactNode;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={onClick}
      className={cx(
        "flex w-full items-start gap-3 rounded-sm px-3 py-2 text-left transition-colors duration-100 hover:bg-fill-2 focus-visible:bg-fill-2 focus-visible:outline-none disabled:opacity-45",
        danger ? "text-danger" : "text-ink",
        selected && "bg-accent-soft",
      )}
    >
      {icon && <span className={cx("mt-0.5 shrink-0 [&_svg]:size-4", danger ? "text-danger" : "text-ink-3")}>{icon}</span>}
      <span className="min-w-0 flex-1">
        <span className="block text-callout">{children}</span>
        {hint && <span className="block text-caption text-ink-3">{hint}</span>}
      </span>
      {trailing}
      {selected && <Check className="mt-0.5 size-4 shrink-0 text-accent-ink" />}
    </button>
  );
}

export function MenuSeparator() {
  return <div role="separator" className="mx-2 my-1 h-px bg-sep" />;
}

/* ───────────── 数字：等宽 + 变化时轻微上滑渐入（首次渲染不动） ───────────── */

export function Num({ value, className }: { value: ReactNode; className?: string }) {
  const initial = useRef(value);
  const changed = initial.current !== value;
  return (
    <span key={String(value)} className={cx("num inline-block", changed && "animate-num-tick", className)}>
      {value}
    </span>
  );
}

/* ───────────── 杂项 ───────────── */

export function VersionJump({ from, to, className }: { from: string | null | undefined; to: string | null | undefined; tone?: Tone; className?: string }) {
  const changed = !!to && !!from && to !== from;
  return (
    <span className={cx("num inline-flex min-w-0 items-center gap-1 text-footnote whitespace-nowrap", className)} title={changed ? `${from} → ${to}` : (from ?? undefined)}>
      {/* 已装版本优先完整显示（不参与收缩，最多占 60%），空间不够时只截超长的那一段 */}
      <span className={cx("truncate", changed ? "max-w-[60%] shrink-0 text-ink-3" : "min-w-0 text-ink-2")} title={from ?? undefined}>
        {from || "?"}
      </span>
      {changed && (
        <>
          <ArrowRight className="size-3 shrink-0 text-ink-4" />
          <span className="min-w-0 truncate font-medium text-accent-ink" title={to}>{to}</span>
        </>
      )}
    </span>
  );
}

const SOURCE_LABEL: Record<string, string> = { nexus: "N 网", github: "GitHub", moddrop: "ModDrop", curseforge: "CurseForge", custom: "自定义" };
export function SourcePill({ source, className }: { source: string | null | undefined; className?: string }) {
  if (!source) return null;
  return (
    <Badge size="xs" className={className}>
      {SOURCE_LABEL[source.toLowerCase()] ?? source}
    </Badge>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="num inline-flex h-5 min-w-5 items-center justify-center rounded-xs px-1 font-sans text-caption font-medium text-ink-3 shadow-keyline">
      {children}
    </kbd>
  );
}

export function Chip({ children, className, title, mono }: { children: ReactNode; className?: string; title?: string; mono?: boolean }) {
  // 长 UniqueID / 路径这类没有空格的串：限制在父容器宽度内，单行省略，悬停看全文
  return (
    <span
      title={title ?? (typeof children === "string" ? children : undefined)}
      className={cx("inline-flex h-[20px] max-w-full min-w-0 shrink-0 items-center gap-1 rounded-full bg-fill-2 px-2 text-caption text-ink-3", mono && "num", className)}
    >
      <span className="min-w-0 truncate">{children}</span>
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
      className={cx("flex flex-col items-start gap-1 rounded-card bg-fill px-4 py-3 text-left", onClick && "transition-colors hover:bg-fill-2", className)}
    >
      <span className="flex items-center gap-1.5 text-caption text-ink-3 [&_svg]:size-3.5">
        {icon}
        {label}
      </span>
      <span className={cx("num text-title2 font-semibold", tone ? TONE_TEXT[tone] : "text-ink")}>{value}</span>
      {hint && <span className="text-caption text-ink-3">{hint}</span>}
    </Comp>
  );
}

export function KeyValue({ k, v, mono }: { k: ReactNode; v: ReactNode; mono?: boolean }) {
  return (
    <div className="flex min-w-0 items-baseline justify-between gap-3 py-1 text-footnote">
      <span className="shrink-0 text-ink-3">{k}</span>
      <span className={cx("min-w-0 truncate text-right text-ink", mono && "num")} title={textTitle(v)}>{v}</span>
    </div>
  );
}
