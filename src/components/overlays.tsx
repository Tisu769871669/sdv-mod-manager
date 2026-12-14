import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from "lucide-react";
import { cx } from "../lib/format";
import { errorCode, errorHint, errorMessage } from "../lib/errors";
import { Button, Checkbox } from "./ui";

/* ══════════════════════════ Toast ══════════════════════════ */

type ToastTone = "success" | "error" | "warning" | "info";

interface ToastItem {
  id: number;
  tone: ToastTone;
  title: string;
  message?: ReactNode;
  action?: { label: string; onClick: () => void };
}

export interface ToastApi {
  push: (t: {
    tone?: ToastTone;
    title: string;
    message?: ReactNode;
    duration?: number;
    action?: { label: string; onClick: () => void };
  }) => void;
  success: (title: string, message?: ReactNode) => void;
  error: (title: string, err?: unknown) => void;
  warning: (title: string, message?: ReactNode) => void;
  info: (title: string, message?: ReactNode) => void;
}

const ToastCtx = createContext<ToastApi | null>(null);

const TOAST_STYLE: Record<ToastTone, { icon: ReactNode; bar: string }> = {
  success: { icon: <CircleCheck className="size-[18px] text-pine" />, bar: "bg-pine" },
  error: { icon: <CircleAlert className="size-[18px] text-clay" />, bar: "bg-clay" },
  warning: { icon: <TriangleAlert className="size-[18px] text-amber" />, bar: "bg-amber" },
  info: { icon: <Info className="size-[18px] text-mist" />, bar: "bg-mist" },
};

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const seq = useRef(0);
  const dismiss = useCallback((id: number) => setItems((xs) => xs.filter((x) => x.id !== id)), []);

  const push = useCallback<ToastApi["push"]>(
    ({ tone = "info", title, message, duration, action }) => {
      const id = ++seq.current;
      const d = duration ?? (tone === "error" ? 8000 : action ? 6500 : 4200);
      setItems((xs) => [...xs.slice(-3), { id, tone, title, message, action }]);
      if (d > 0) window.setTimeout(() => dismiss(id), d);
    },
    [dismiss],
  );

  const api = useMemo<ToastApi>(
    () => ({
      push,
      success: (title, message) => push({ tone: "success", title, message }),
      error: (title, err) => {
        if (err === undefined) return push({ tone: "error", title });
        const code = errorCode(err);
        const hint = errorHint(err);
        push({
          tone: "error",
          title,
          message: (
            <span>
              {errorMessage(err)}
              {hint && <span className="mt-0.5 block text-ink-mute">{hint}</span>}
              {code && (
                <details className="mt-1 text-[11.5px] text-ink-mute">
                  <summary className="cursor-pointer select-none">查看详情</summary>
                  <code className="num">{code}</code>
                </details>
              )}
            </span>
          ),
        });
      },
      warning: (title, message) => push({ tone: "warning", title, message }),
      info: (title, message) => push({ tone: "info", title, message }),
    }),
    [push],
  );

  return (
    <ToastCtx.Provider value={api}>
      {children}
      {createPortal(
        <div className="pointer-events-none fixed right-5 bottom-12 z-[90] flex w-[380px] max-w-[calc(100vw-40px)] flex-col gap-2" aria-live="polite">
          {items.map((t) => (
            <div
              key={t.id}
              role="status"
              className="pointer-events-auto relative flex animate-toast-in items-start gap-3 overflow-hidden rounded-[16px] border border-line bg-n-raised py-3.5 pr-3 pl-4 shadow-raised"
            >
              <span className={cx("absolute inset-y-0 left-0 w-1", TOAST_STYLE[t.tone].bar)} />
              <div className="mt-px">{TOAST_STYLE[t.tone].icon}</div>
              <div className="min-w-0 flex-1">
                <p className="text-[14px] font-semibold text-ink">{t.title}</p>
                {t.message && <div className="mt-0.5 text-[12.5px] break-words text-ink-soft">{t.message}</div>}
                {t.action && (
                  <button
                    type="button"
                    data-toast-action=""
                    className="mt-2 rounded-lg bg-pine-soft px-2.5 py-1 text-[12.5px] font-semibold text-pine hover:brightness-95"
                    onClick={() => {
                      t.action?.onClick();
                      dismiss(t.id);
                    }}
                  >
                    {t.action.label}
                  </button>
                )}
              </div>
              <button
                type="button"
                aria-label="关闭"
                onClick={() => dismiss(t.id)}
                className="rounded p-0.5 text-ink-faint hover:bg-linen hover:text-ink"
              >
                <X className="size-3.5" />
              </button>
            </div>
          ))}
        </div>,
        document.body,
      )}
    </ToastCtx.Provider>
  );
}

export function useToast(): ToastApi {
  const ctx = useContext(ToastCtx);
  if (!ctx) throw new Error("useToast must be used inside ToastProvider");
  return ctx;
}

/* ══════════════════════════ Modal ══════════════════════════ */

const modalStack: object[] = [];

export function Modal({
  open,
  onClose,
  title,
  subtitle,
  icon,
  children,
  footer,
  width = "max-w-lg",
  tone = "default",
}: {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  subtitle?: ReactNode;
  icon?: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  width?: string;
  tone?: "default" | "danger" | "warning";
}) {
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const dialogRef = useRef<HTMLDivElement>(null);
  // 可访问性：打开时把焦点移入弹窗，Tab 在弹窗内循环，关闭后焦点回到触发按钮
  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    const t = window.setTimeout(() => {
      const el = dialogRef.current;
      if (!el || el.contains(document.activeElement)) return;
      const first = el.querySelector<HTMLElement>("[autofocus], input:not([disabled]), select, textarea, [data-autofocus]") ??
        el.querySelector<HTMLElement>("button:not([disabled]):not([aria-label='关闭'])");
      first?.focus();
    }, 30);
    const trap = (e: KeyboardEvent) => {
      const el = dialogRef.current;
      if (e.key !== "Tab" || !el || modalStack[modalStack.length - 1] !== tokenRef.current) return;
      const f = [...el.querySelectorAll<HTMLElement>("a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex='-1'])")].filter((x) => x.offsetParent !== null);
      if (f.length === 0) return;
      const i = f.indexOf(document.activeElement as HTMLElement);
      if (e.shiftKey && (i <= 0)) {
        e.preventDefault();
        f[f.length - 1].focus();
      } else if (!e.shiftKey && i === f.length - 1) {
        e.preventDefault();
        f[0].focus();
      }
    };
    window.addEventListener("keydown", trap);
    return () => {
      window.clearTimeout(t);
      window.removeEventListener("keydown", trap);
      prev?.focus?.();
    };
  }, [open]);
  const tokenRef = useRef<object | null>(null);
  useEffect(() => {
    if (!open) return;
    // 叠加弹窗（如对比弹窗内再开灯箱）时，Esc 只关闭最上层
    const token = {};
    tokenRef.current = token;
    modalStack.push(token);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && modalStack[modalStack.length - 1] === token) {
        e.stopPropagation();
        closeRef.current();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      const i = modalStack.indexOf(token);
      if (i >= 0) modalStack.splice(i, 1);
    };
  }, [open]);

  if (!open) return null;
  return createPortal(
    <div className="fixed inset-0 z-[75] flex items-center justify-center p-6">
      <div className="absolute inset-0 animate-fade-in bg-[#1b140c]/40 backdrop-blur-[2px]" onClick={onClose} />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        ref={dialogRef}
        className={cx(
          "relative flex max-h-[88vh] w-full animate-pop-in flex-col overflow-hidden rounded-[var(--n-radius-lg)] border bg-surface shadow-raised",
          tone === "danger" ? "border-clay-line" : tone === "warning" ? "border-amber-line" : "border-line",
          width,
        )}
      >
        <div className="flex items-start justify-between gap-3 border-b border-line px-6 py-4">
          <div className="flex min-w-0 items-center gap-2.5">
            {icon}
            <div className="min-w-0">
              <h2 className="text-[17px] font-bold text-ink">{title}</h2>
              {subtitle && <p className="mt-0.5 text-[13px] text-ink-mute">{subtitle}</p>}
            </div>
          </div>
          <button type="button" aria-label="关闭" onClick={onClose} className="rounded-lg p-1.5 text-ink-mute hover:bg-linen hover:text-ink">
            <X className="size-4" />
          </button>
        </div>
        <div className="scroll-thin flex-1 overflow-y-auto px-6 py-5">{children}</div>
        {footer && <div className="flex flex-wrap items-center justify-end gap-2 border-t border-line bg-canvas/60 px-6 py-3.5">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}

export function ModalIcon({ tone = "pine", children }: { tone?: "pine" | "clay" | "amber" | "mist"; children: ReactNode }) {
  const cls = {
    pine: "bg-pine-soft text-pine",
    clay: "bg-clay-soft text-clay",
    amber: "bg-amber-soft text-amber-ink",
    mist: "bg-mist-soft text-mist",
  }[tone];
  return <span className={cx("flex size-8 shrink-0 items-center justify-center rounded-lg", cls)}>{children}</span>;
}

/* ══════════════════════════ Confirm ══════════════════════════ */

interface ConfirmOptions {
  title: string;
  message?: ReactNode;
  confirmText?: string;
  cancelText?: string;
  tone?: "default" | "danger";
  acknowledge?: string;
}

type ConfirmFn = (opts: ConfirmOptions) => Promise<boolean>;

const ConfirmCtx = createContext<ConfirmFn | null>(null);

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<(ConfirmOptions & { resolve: (v: boolean) => void }) | null>(null);
  const [ack, setAck] = useState(false);

  const confirm = useCallback<ConfirmFn>(
    (opts) =>
      new Promise<boolean>((resolve) => {
        setAck(false);
        setState({ ...opts, resolve });
      }),
    [],
  );

  const close = (v: boolean) => {
    state?.resolve(v);
    setState(null);
  };
  const danger = state?.tone === "danger";

  return (
    <ConfirmCtx.Provider value={confirm}>
      {children}
      <Modal
        open={!!state}
        onClose={() => close(false)}
        title={state?.title ?? ""}
        tone={state?.tone}
        icon={
          danger ? (
            <ModalIcon tone="clay">
              <TriangleAlert className="size-4" />
            </ModalIcon>
          ) : (
            <ModalIcon>
              <Info className="size-4" />
            </ModalIcon>
          )
        }
        footer={
          <>
            <Button variant="ghost" onClick={() => close(false)}>
              {state?.cancelText ?? "取消"}
            </Button>
            <Button
              autoFocus
              variant={danger ? "danger" : "primary"}
              disabled={!!state?.acknowledge && !ack}
              onClick={() => close(true)}
            >
              {state?.confirmText ?? "确认"}
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-[13px] leading-relaxed text-ink-soft">
          {state?.message}
          {state?.acknowledge && (
            <div className="rounded-lg border border-clay-line bg-clay-soft/60 px-3 py-2.5">
              <Checkbox tone="clay" checked={ack} onChange={setAck} label={<span className="text-clay-ink">{state.acknowledge}</span>} />
            </div>
          )}
        </div>
      </Modal>
    </ConfirmCtx.Provider>
  );
}

export function useConfirm(): ConfirmFn {
  const ctx = useContext(ConfirmCtx);
  if (!ctx) throw new Error("useConfirm must be used inside ConfirmProvider");
  return ctx;
}

/* ══════════════════════════ Drawer ══════════════════════════ */

export function Drawer({
  open,
  onClose,
  children,
  width = "w-[680px]",
}: {
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  width?: string;
}) {
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const asideRef = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    const t = window.setTimeout(() => asideRef.current?.focus(), 30);
    return () => {
      window.clearTimeout(t);
      if (prev && document.contains(prev)) prev.focus({ preventScroll: true });
    };
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !document.querySelector("[role=dialog][aria-modal=true]")) closeRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  if (!open) return null;
  return createPortal(
    <div className="fixed inset-0 z-[60] flex justify-end">
      <div className="absolute inset-0 animate-fade-in bg-[#1b140c]/25" onClick={onClose} />
      <aside
        ref={asideRef}
        tabIndex={-1}
        role="dialog"
        aria-label="模组详情"
        className={cx(
          "relative flex h-full max-w-[94vw] animate-slide-in outline-none flex-col rounded-l-[var(--n-radius-lg)] border-l border-line bg-canvas shadow-drawer",
          width,
        )}
      >
        {children}
      </aside>
    </div>,
    document.body,
  );
}

/* ══════════════════════════ Popover (simple dropdown) ══════════════════════════ */

export function Popover({
  open,
  onClose,
  anchorClass = "left-0 top-full mt-1.5",
  children,
  className,
}: {
  open: boolean;
  onClose: () => void;
  anchorClass?: string;
  children: ReactNode;
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) closeRef.current();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && closeRef.current();
    const t = window.setTimeout(() => document.addEventListener("mousedown", onDown), 0);
    window.addEventListener("keydown", onKey);
    return () => {
      window.clearTimeout(t);
      document.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);
  if (!open) return null;
  return (
    <div
      ref={ref}
      className={cx(
        "absolute z-[65] animate-pop-in overflow-hidden rounded-[16px] border border-line bg-n-raised shadow-raised",
        anchorClass,
        className,
      )}
    >
      {children}
    </div>
  );
}
