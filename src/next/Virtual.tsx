// 零依赖虚拟滚动：固定行高列表 / 自适应列数网格。只渲染可视区 + overscan，450+ 项滚动与筛选无卡顿。
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";

function useViewport(ref: RefObject<HTMLElement | null>) {
  const [vp, setVp] = useState({ top: 0, height: 800, width: 1000 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    let raf = 0;
    const read = () => {
      raf = 0;
      setVp((p) =>
        p.top === el.scrollTop && p.height === el.clientHeight && p.width === el.clientWidth
          ? p
          : { top: el.scrollTop, height: el.clientHeight, width: el.clientWidth },
      );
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
  const vp = useViewport(ref);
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
  const end = Math.min(items.length, Math.ceil((top + vp.height) / rowHeight) + overscan);
  return (
    <div ref={ref} className={className} style={{ overflowY: "auto", position: "relative" }}>
      <div ref={headerRef}>{header}</div>
      <div role="list" aria-label={ariaLabel} style={{ height: items.length * rowHeight, position: "relative" }}>
        {items.slice(start, end).map((it, i) => (
          <div
            role="listitem"
            key={getKey(it)}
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
  overscan?: number;
  getKey: (item: T) => string;
  renderCell: (item: T, index: number) => ReactNode;
  className?: string;
  header?: ReactNode;
  resetKey?: unknown;
  ariaLabel?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const vp = useViewport(ref);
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
  const top = Math.max(0, vp.top - headerH - padding);
  const r0 = Math.max(0, Math.floor(top / stride) - overscan);
  const r1 = Math.min(rows, Math.ceil((top + vp.height) / stride) + overscan);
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
          style={{ position: "absolute", top: r * stride, left: c * (colW + gap), width: colW, height: rh }}
        >
          {renderCell(it, idx)}
        </div>,
      );
    }
  }
  return (
    <div ref={ref} className={className} style={{ overflowY: "auto", position: "relative" }}>
      <div ref={headerRef}>{header}</div>
      <div style={{ padding }}>
        <div role="list" aria-label={ariaLabel} style={{ position: "relative", height: Math.max(0, rows * stride - gap) }}>
          {cells}
        </div>
      </div>
    </div>
  );
}
