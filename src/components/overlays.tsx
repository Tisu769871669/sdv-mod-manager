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
      const d = duration ?? (tone === "error" ? 7000 : 4200);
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
              {code && <code className="num mt-1 inline-block rounded bg-linen px-1 text-[10.5px] text-ink-mute">{code}</code>}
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
        <div className="pointer-events-none fixed right-4 bottom-10 z-[90] flex w-[360px] flex-col gap-2" aria-live="polite">
          {items.map((t) => (
            <div
              key={t.id}
              role="status"
              className="pointer-events-auto relative flex animate-toast-in items-start gap-3 overflow-hidden rounded-xl border border-line bg-surface py-3 pr-3 pl-4 shadow-raised"
            >
              <span className={cx("absolute inset-y-0 left-0 w-1", TOAST_STYLE[t.tone].bar)} />
              <div className="mt-px">{TOAST_STYLE[t.tone].icon}</div>
              <div className="min-w-0 flex-1">
                <p className="text-[13px] font-semibold text-ink">{t.title}</p>
                {t.message && <div className="mt-0.5 text-[12px] break-words text-ink-soft">{t.message}</div>}
                {t.action && (
                  <button
                    type="button"
                    className="mt-1.5 text-[12px] font-semibold text-pine hover:underline"
                    onClick={() => {
                      t.action?.onClick();
                      dismiss(t.id);
                    }}
                  >
                    {t.action.label} →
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
  useEffect(() => {
    if (!open) return;
    // 叠加弹窗（如对比弹窗内再开灯箱）时，Esc 只关闭最上层
    const token = {};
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
      <div className="absolute inset-0 animate-fade-in bg-[#2b2620]/30 backdrop-blur-[2px]" onClick={onClose} />
      <div
        role="dialog"
        aria-modal="true"
        className={cx(
          "relative flex max-h-[86vh] w-full animate-pop-in flex-col overflow-hidden rounded-2xl border bg-surface shadow-raised",
          tone === "danger" ? "border-clay-line" : tone === "warning" ? "border-amber-line" : "border-line",
          width,
        )}
      >
        <div className="flex items-start justify-between gap-3 border-b border-line px-5 py-3.5">
          <div className="flex min-w-0 items-center gap-2.5">
            {icon}
            <div className="min-w-0">
              <h2 className="text-[15px] font-semibold text-ink">{title}</h2>
              {subtitle && <p className="mt-0.5 text-[12px] text-ink-mute">{subtitle}</p>}
            </div>
          </div>
          <button type="button" aria-label="关闭" onClick={onClose} className="rounded-md p-1 text-ink-mute hover:bg-linen hover:text-ink">
            <X className="size-4" />
          </button>
        </div>
        <div className="scroll-thin flex-1 overflow-y-auto px-5 py-4">{children}</div>
        {footer && <div className="flex items-center justify-end gap-2 border-t border-line bg-canvas/60 px-5 py-3">{footer}</div>}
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
    <div className="fixed inset-x-0 top-[52px] bottom-7 z-[60] flex justify-end">
      <div className="absolute inset-0 animate-fade-in bg-[#2b2620]/15" onClick={onClose} />
      <aside
        className={cx(
          "relative flex h-full max-w-[94vw] animate-slide-in flex-col border-l border-line bg-canvas shadow-drawer",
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
        "absolute z-[65] animate-pop-in overflow-hidden rounded-xl border border-line bg-surface shadow-raised",
        anchorClass,
        className,
      )}
    >
      {children}
    </div>
  );
}
