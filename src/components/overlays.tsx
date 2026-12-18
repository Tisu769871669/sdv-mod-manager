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

type ToastTone = "success" | "error" | "warning" | "accent";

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
  success: { icon: <CircleCheck className="size-[18px] text-success" />, bar: "" },
  error: { icon: <CircleAlert className="size-[18px] text-danger" />, bar: "" },
  warning: { icon: <TriangleAlert className="size-[18px] text-warning" />, bar: "" },
  accent: { icon: <Info className="size-[18px] text-ink-3" />, bar: "" },
};

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const seq = useRef(0);
  const dismiss = useCallback((id: number) => setItems((xs) => xs.filter((x) => x.id !== id)), []);

  const push = useCallback<ToastApi["push"]>(
    ({ tone = "accent", title, message, duration, action }) => {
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
              {hint && <span className="mt-0.5 block text-ink-3">{hint}</span>}
              {code && (
                <details className="mt-1 text-caption text-ink-3">
                  <summary className="cursor-pointer select-none">查看详情</summary>
                  <code className="num">{code}</code>
                </details>
              )}
            </span>
          ),
        });
      },
      warning: (title, message) => push({ tone: "warning", title, message }),
      info: (title, message) => push({ tone: "accent", title, message }),
    }),
    [push],
  );

  return (
    <ToastCtx.Provider value={api}>
      {children}
      {createPortal(
        <div className="pointer-events-none fixed right-5 bottom-12 z-[90] flex w-[360px] max-w-[calc(100vw-40px)] flex-col gap-2" aria-live="polite">
          {items.map((t) => (
            <div
              key={t.id}
              role="status"
              className="material-float pointer-events-auto relative flex animate-toast-in items-start gap-3 overflow-hidden rounded-card py-3 pr-3 pl-4 shadow-float"
            >
              <div className="mt-px">{TOAST_STYLE[t.tone].icon}</div>
              <div className="min-w-0 flex-1">
                <p className="text-callout font-semibold text-ink">{t.title}</p>
                {t.message && <div className="mt-0.5 text-footnote break-words text-ink-2">{t.message}</div>}
                {t.action && (
                  <button
                    type="button"
                    data-toast-action=""
                    className="press mt-2 rounded-sm bg-fill-2 px-2.5 py-1 text-footnote font-medium text-accent-ink hover:bg-fill-3"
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
                className="rounded-full p-1 text-ink-4 hover:bg-fill-2 hover:text-ink"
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
  dismissible = true,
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
  /** false：不显示右上角关闭按钮，Esc 和点背景都关不掉（只能点弹窗里的按钮，比如回退后必须立即重启） */
  dismissible?: boolean;
}) {
  const closeRef = useRef(onClose);
  closeRef.current = dismissible ? onClose : () => {};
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
      <div className="absolute inset-0 animate-fade-in bg-scrim" onClick={dismissible ? onClose : undefined} />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={typeof title === "string" ? title : undefined}
        ref={dialogRef}
        className={cx(
          "material-float relative flex max-h-[88vh] w-full animate-pop-in flex-col overflow-hidden rounded-sheet shadow-sheet",
          tone === "danger" && "ring-1 ring-danger/30",
          width,
        )}
      >
        <div className="flex items-start justify-between gap-3 px-6 pt-5 pb-3">
          <div className="flex min-w-0 items-center gap-2.5">
            {icon}
            <div className="min-w-0">
              <h2 className="text-title3 font-semibold [overflow-wrap:anywhere] text-ink">{title}</h2>
              {subtitle && <p className="mt-0.5 text-footnote text-ink-3">{subtitle}</p>}
            </div>
          </div>
          {dismissible && (
            <button type="button" aria-label="关闭" onClick={onClose} className="grid size-7 place-items-center rounded-full bg-fill-2 text-ink-3 hover:bg-fill-3 hover:text-ink">
              <X className="size-3.5" />
            </button>
          )}
        </div>
        <div className="scroll-thin flex-1 overflow-y-auto px-6 pt-2 pb-5">{children}</div>
        {footer && <div className="flex flex-wrap items-center justify-end gap-2 px-6 pt-2 pb-5">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}

export function ModalIcon({ tone = "accent", children }: { tone?: "accent" | "neutral" | "danger" | "warning"; children: ReactNode }) {
  const cls = { accent: "text-ink-2", neutral: "text-ink-2", danger: "text-danger", warning: "text-warning" }[tone];
  return <span className={cx("flex size-9 shrink-0 items-center justify-center rounded-full bg-fill-2 [&_svg]:size-[18px]", cls)}>{children}</span>;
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
            <ModalIcon tone="danger">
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
        <div className="space-y-3 text-callout leading-relaxed text-ink-2">
          {state?.message}
          {state?.acknowledge && (
            <div className="rounded-ctl bg-danger-soft px-3 py-2.5">
              <Checkbox checked={ack} onChange={setAck} label={<span className="text-danger">{state.acknowledge}</span>} />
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
  label = "模组详情",
}: {
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  width?: string;
  /** 读屏器念的抽屉名称 */
  label?: string;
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
      <div className="absolute inset-0 animate-fade-in bg-scrim/60" onClick={onClose} />
      <aside
        ref={asideRef}
        tabIndex={-1}
        role="dialog"
        aria-label={label}
        className={cx(
          "material-float relative my-2 mr-2 flex h-[calc(100%-16px)] max-w-[94vw] animate-slide-in flex-col overflow-hidden rounded-sheet shadow-sheet outline-none",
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
        "material-float absolute z-[65] animate-pop-in overflow-hidden rounded-card shadow-float",
        anchorClass,
        className,
      )}
    >
      {children}
    </div>
  );
}
