// 零依赖虚拟滚动：固定行高列表 / 自适应列数网格。只渲染可视区 + overscan，450+ 项滚动与筛选无卡顿。
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactNode, type RefObject } from "react";

/** quantum：滚动距离按此粒度量化，只有跨过一个粒度才触发重渲染（配合 overscan，滚动时几乎不跑 React） */
function useViewport(ref: RefObject<HTMLElement | null>, quantum = 1) {
  const qRef = useRef(quantum);
  qRef.current = Math.max(1, quantum);
  const [vp, setVp] = useState({ top: 0, height: 800, width: 1000 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    let raf = 0;
    const read = () => {
      raf = 0;
      const top = Math.floor(el.scrollTop / qRef.current) * qRef.current;
      setVp((p) => (p.top === top && p.height === el.clientHeight && p.width === el.clientWidth ? p : { top, height: el.clientHeight, width: el.clientWidth }));
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(read);
    };
    read();
    el.addEventListener("scroll", onScroll, { passive: true });
    const ro = new ResizeObserver(read);
    ro.observe(el);
    return () => {
      el.removeEventListener("scroll", onScroll);
      ro.disconnect();
      if (raf) cancelAnimationFrame(raf);
    };
  }, [ref]);
  return vp;
}

/** 键盘导航：方向键在虚拟列表中移动焦点（屏幕外的行会先滚动渲染出来再聚焦） */
function focusIndex(el: HTMLElement, index: number, rowTop: number, rowH: number, headerH: number) {
  const top = headerH + rowTop;
  if (top < el.scrollTop + headerH) el.scrollTop = Math.max(0, top - headerH);
  else if (top + rowH > el.scrollTop + el.clientHeight) el.scrollTop = top + rowH - el.clientHeight;
  let tries = 0;
  const tick = () => {
    const target = el.querySelector<HTMLElement>(`[data-row-index="${index}"] [data-row-focus]`);
    if (target) target.focus({ preventScroll: true });
    else if (tries++ < 6) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}

function navDelta(key: string, cols: number, page: number): number | "home" | "end" | null {
  switch (key) {
    case "ArrowDown":
      return cols;
    case "ArrowUp":
      return -cols;
    case "ArrowRight":
      return cols > 1 ? 1 : null;
    case "ArrowLeft":
      return cols > 1 ? -1 : null;
    case "PageDown":
      return page * cols;
    case "PageUp":
      return -page * cols;
    case "Home":
      return "home";
    case "End":
      return "end";
    default:
      return null;
  }
}

export function VirtualList<T>({
  items,
  rowHeight,
  overscan = 8,
  getKey,
  renderRow,
  className,
  header,
  footer,
  resetKey,
  ariaLabel,
}: {
  items: T[];
  rowHeight: number;
  overscan?: number;
  getKey: (item: T) => string;
  renderRow: (item: T, index: number) => ReactNode;
  className?: string;
  header?: ReactNode;
  footer?: ReactNode;
  /** 变化时滚回顶部（例如筛选条件变化） */
  resetKey?: unknown;
  ariaLabel?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const vp = useViewport(ref, rowHeight * 3);
  const headerRef = useRef<HTMLDivElement>(null);
  const [headerH, setHeaderH] = useState(0);
  useLayoutEffect(() => {
    const h = headerRef.current;
    if (!h) return;
    const ro = new ResizeObserver(() => setHeaderH(h.offsetHeight));
    ro.observe(h);
    setHeaderH(h.offsetHeight);
    return () => ro.disconnect();
  }, []);
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = 0;
  }, [resetKey]);
  const top = Math.max(0, vp.top - headerH);
  const start = Math.max(0, Math.floor(top / rowHeight) - overscan);
  const end = Math.min(items.length, Math.ceil((top + vp.height) / rowHeight) + overscan + 3);
  const onKeyDown = (e: ReactKeyboardEvent) => {
    const t = e.target as HTMLElement;
    if (!t.hasAttribute("data-row-focus")) return;
    const cur = Number(t.closest("[data-row-index]")?.getAttribute("data-row-index"));
    const d = navDelta(e.key, 1, Math.max(1, Math.floor(vp.height / rowHeight) - 1));
    if (d === null || Number.isNaN(cur)) return;
    e.preventDefault();
    const next = d === "home" ? 0 : d === "end" ? items.length - 1 : Math.max(0, Math.min(items.length - 1, cur + d));
    if (ref.current) focusIndex(ref.current, next, next * rowHeight, rowHeight, headerH);
  };
  return (
    <div ref={ref} className={className} style={{ overflowY: "auto", position: "relative" }} onKeyDown={onKeyDown}>
      <div ref={headerRef}>{header}</div>
      <div role="list" aria-label={ariaLabel} style={{ height: items.length * rowHeight, position: "relative" }}>
        {items.slice(start, end).map((it, i) => (
          <div
            role="listitem"
            key={getKey(it)}
            data-row-index={start + i}
            aria-posinset={start + i + 1}
            aria-setsize={items.length}
            style={{ position: "absolute", top: (start + i) * rowHeight, left: 0, right: 0, height: rowHeight }}
          >
            {renderRow(it, start + i)}
          </div>
        ))}
      </div>
      {footer}
    </div>
  );
}

export function VirtualGrid<T>({
  items,
  minColWidth,
  rowHeight,
  gap = 16,
  padding = 24,
  padTop,
  overscan = 3,
  getKey,
  renderCell,
  className,
  header,
  resetKey,
  ariaLabel,
}: {
  items: T[];
  minColWidth: number;
  /** 行高（不含 gap）；可根据列宽计算 */
  rowHeight: number | ((colWidth: number) => number);
  gap?: number;
  padding?: number;
  /** 顶部内边距（默认同 padding） */
  padTop?: number;
  overscan?: number;
  getKey: (item: T) => string;
  renderCell: (item: T, index: number) => ReactNode;
  className?: string;
  header?: ReactNode;
  resetKey?: unknown;
  ariaLabel?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const vp = useViewport(ref, 120);
  const headerRef = useRef<HTMLDivElement>(null);
  const [headerH, setHeaderH] = useState(0);
  useLayoutEffect(() => {
    const h = headerRef.current;
    if (!h) return;
    const ro = new ResizeObserver(() => setHeaderH(h.offsetHeight));
    ro.observe(h);
    setHeaderH(h.offsetHeight);
    return () => ro.disconnect();
  }, []);
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = 0;
  }, [resetKey]);
  const inner = Math.max(0, vp.width - padding * 2);
  const cols = Math.max(1, Math.floor((inner + gap) / (minColWidth + gap)));
  const colW = (inner - gap * (cols - 1)) / cols;
  const rh = typeof rowHeight === "function" ? rowHeight(colW) : rowHeight;
  const rows = Math.ceil(items.length / cols);
  const stride = rh + gap;
  const top = Math.max(0, vp.top - headerH - (padTop ?? padding));
  const r0 = Math.max(0, Math.floor(top / stride) - overscan);
  const r1 = Math.min(rows, Math.ceil((top + vp.height + 120) / stride) + overscan);
  const onKeyDown = (e: ReactKeyboardEvent) => {
    const t = e.target as HTMLElement;
    if (!t.hasAttribute("data-row-focus")) return;
    const cur = Number(t.closest("[data-row-index]")?.getAttribute("data-row-index"));
    const d = navDelta(e.key, cols, Math.max(1, Math.floor(vp.height / stride) - 1));
    if (d === null || Number.isNaN(cur)) return;
    e.preventDefault();
    const next = d === "home" ? 0 : d === "end" ? items.length - 1 : Math.max(0, Math.min(items.length - 1, cur + d));
    if (ref.current) focusIndex(ref.current, next, (padTop ?? padding) + Math.floor(next / cols) * stride, rh, headerH);
  };
  const cells: ReactNode[] = [];
  for (let r = r0; r < r1; r++) {
    for (let c = 0; c < cols; c++) {
      const idx = r * cols + c;
      if (idx >= items.length) break;
      const it = items[idx];
      cells.push(
        <div
          role="listitem"
          key={getKey(it)}
          data-row-index={idx}
          aria-posinset={idx + 1}
          aria-setsize={items.length}
          style={{ position: "absolute", top: r * stride, left: c * (colW + gap), width: colW, height: rh }}
        >
          {renderCell(it, idx)}
        </div>,
      );
    }
  }
  return (
    <div ref={ref} className={className} style={{ overflowY: "auto", position: "relative" }} onKeyDown={onKeyDown}>
      <div ref={headerRef}>{header}</div>
      <div style={{ padding: `${padTop ?? padding}px ${padding}px ${padding}px` }}>
        <div role="list" aria-label={ariaLabel} style={{ position: "relative", height: Math.max(0, rows * stride - gap) }}>
          {cells}
        </div>
      </div>
    </div>
  );
}
