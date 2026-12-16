// 在页面里运行的布局审计（被 tests/e2e/layout.mjs 通过 page.evaluate 注入；必须自包含，不能引用外部变量）。
// 只看「肉眼可见的错位」，按类别返回问题：
//   overlap        同一层里两段文字的实际字形包围盒相交（例：模组名溢出盖住汉化名）
//   escape         文字画到了所在单元格 / 卡片 / 行的外面
//   clipped        文字被某个 overflow:hidden 的祖先硬切掉，而不是省略号
//   truncate       带 truncate（text-overflow: ellipsis）的元素本身没被约束住，省略号没生效并溢出到外面
//   hscroll        不该出现的横向滚动条（overflow-y:auto 的区域里内容横向超宽；或整个文档超宽）
//   label-wrap     很短的标签 / 徽标 / 版本号被挤成两行（「已是 / 最新」「2.0. / 6」这类乱码式换行）
//   tooltip        可见的提示框超出视口或被祖先裁切
//   pill-wrap      胶囊形（全圆角）的工具条 / 按钮组里的内容被挤成了多行
// 另外返回 warn（不算失败）：
//   hscroll-intended   明确声明了 overflow-x-auto 的区域（如分段控件）此刻需要横向滚动
//   no-title           被省略号截断的文字，自己和祖先都没有 title / aria-label / Tooltip 可看全名
export function auditLayout() {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const issues = [];
  const warns = [];
  const styleCache = new Map();
  const css = (el) => {
    let s = styleCache.get(el);
    if (!s) styleCache.set(el, (s = getComputedStyle(el)));
    return s;
  };
  const R = (r) => ({ l: r.left, t: r.top, r: r.right, b: r.bottom });
  const inter = (a, b) => ({ l: Math.max(a.l, b.l), t: Math.max(a.t, b.t), r: Math.min(a.r, b.r), b: Math.min(a.b, b.b) });
  const w = (r) => r.r - r.l;
  const h = (r) => r.b - r.t;
  const empty = (r) => w(r) <= 0.5 || h(r) <= 0.5;
  const text = (el) => (el.textContent || "").replace(/\s+/g, " ").trim();
  const ignored = (el) => {
    if (el.closest("[data-layout-ignore], svg, script, style, noscript, template, option")) return true;
    // 收起的 <details> 里除了 summary 都不渲染
    const d = el.closest("details:not([open])");
    return !!d && !el.closest("summary");
  };
  const describe = (el) => {
    const parts = [];
    for (let a = el, i = 0; a && a !== document.body && i < 4; a = a.parentElement, i++) {
      let s = a.tagName.toLowerCase();
      const id = a.getAttribute("data-testid") || a.getAttribute("role") || a.getAttribute("aria-label");
      if (id) s += `[${id.slice(0, 24)}]`;
      parts.unshift(s);
    }
    return `${parts.join(">")} “${text(el).slice(0, 48)}”`;
  };

  // 透明度 / 可见性
  const visible = (el) => {
    for (let a = el; a && a !== document.documentElement; a = a.parentElement) {
      const s = css(a);
      if (s.display === "none" || s.visibility === "hidden" || s.visibility === "collapse") return false;
      if (Number(s.opacity) < 0.15) return false;
    }
    return true;
  };

  const clips = (s) => s.overflowX !== "visible" || s.overflowY !== "visible";
  const scrolls = (s) => /auto|scroll/.test(s.overflowX) || /auto|scroll/.test(s.overflowY);
  // 元素可见区域：被所有 overflow≠visible 的祖先和视口裁切（遇到 fixed 祖先就停，它脱离了外层裁切）
  const clipChain = (el) => {
    const chain = [];
    let containingFixed = false;
    for (let a = el.parentElement; a && a !== document.documentElement; a = a.parentElement) {
      const s = css(a);
      if (clips(s)) chain.push({ el: a, rect: R(a.getBoundingClientRect()), scroll: scrolls(s) });
      if (s.position === "fixed") {
        containingFixed = true;
        break;
      }
    }
    return { chain, containingFixed };
  };

  const lineRects = (el) => {
    const out = [];
    for (const n of el.childNodes) {
      if (n.nodeType !== 3 || !n.textContent.trim()) continue;
      const rg = document.createRange();
      rg.selectNodeContents(n);
      for (const r of rg.getClientRects()) if (r.width > 0.5 && r.height > 0.5) out.push(R(r));
    }
    return out;
  };

  const CELL = "td, th, [role=cell], [role=gridcell], [role=columnheader], .card, [role=menuitem], [role=option], [role=tab]";
  // 省略号只对块级容器里的行内内容生效；写在 flex / grid 容器上的 truncate 只会硬切（文字是匿名弹性项）
  const ellipsisOf = (el) => {
    const s = css(el);
    return s.textOverflow === "ellipsis" && s.overflowX !== "visible" && !/flex|grid/.test(s.display);
  };
  const hasTitle = (el) => {
    for (let a = el, i = 0; a && i < 6; a = a.parentElement, i++) {
      if (a.getAttribute("title") || a.getAttribute("aria-label") || a.parentElement?.querySelector(":scope > [role=tooltip]")) return true;
      if (a.matches("[data-tip]")) return true;
    }
    return false;
  };
  // 叠放层：最近的滚动容器 / fixed / 带 z-index 的定位元素 / 对话框 / 提示框
  const layerOf = (el) => {
    for (let a = el.parentElement; a; a = a.parentElement) {
      if (a === document.body) return a;
      const s = css(a);
      if (scrolls(s) || s.position === "fixed" || s.position === "sticky") return a;
      if (s.position !== "static" && s.zIndex !== "auto") return a;
      if (/^(dialog|tooltip|menu|listbox)$/.test(a.getAttribute("role") || "")) return a;
    }
    return document.body;
  };
  const opaque = (el) => {
    const s = css(el);
    if (s.backdropFilter && s.backdropFilter !== "none") return true;
    if (s.backgroundImage && s.backgroundImage !== "none") return true;
    const m = s.backgroundColor.match(/rgba?\(([^)]+)\)/);
    if (!m) return /color\(|oklch|lab\(/.test(s.backgroundColor) && !/\/\s*0(\.0+)?\)/.test(s.backgroundColor);
    const p = m[1].split(/[ ,/]+/).filter(Boolean);
    return p.length < 4 || Number(p[3]) >= 0.5;
  };

  // ── 收集文字元素 ──
  const items = [];
  const all = document.body.querySelectorAll("*");
  for (const el of all) {
    let own = false;
    for (const n of el.childNodes) if (n.nodeType === 3 && n.textContent.trim()) own = true;
    if (!own || ignored(el)) continue;
    if (!visible(el)) continue;
    const lines = lineRects(el);
    if (!lines.length) continue;
    const { chain } = clipChain(el);
    let view = { l: 0, t: 0, r: vw, b: vh };
    for (const c of chain) view = inter(view, c.rect);
    const selfClip = clips(css(el)) ? R(el.getBoundingClientRect()) : null;
    const painted = lines.map((ln) => inter(selfClip ? inter(ln, selfClip) : ln, view)).filter((r) => !empty(r));
    if (!painted.length) continue;
    items.push({ el, lines, painted, chain, layer: layerOf(el), ell: ellipsisOf(el) });
  }

  // 出问题的元素打上 data-li，方便截图时描框
  const push = (kind, el, extra = "") => {
    el.setAttribute("data-li", "");
    issues.push({ kind, where: describe(el), extra });
  };

  for (const it of items) {
    const { el, lines, painted, chain } = it;
    // clipped：文字被 overflow:hidden（非滚动）的祖先横向切掉
    const cutBy = chain.find((c) => !c.scroll && lines.some((ln) => ln.r > c.rect.r + 2 || ln.l < c.rect.l - 2) && painted.some((p) => p.r >= c.rect.r - 1 || p.l <= c.rect.l + 1));
    // 横向滚动条里滚出可视区的内容（比如首页「有新版本」货架最右边露半张的封面）被外层切掉是预期的：
    // 离文字更近的滚动容器本身就已经把它滚到了视口外
    const scrolledOut =
      cutBy && chain.slice(0, chain.indexOf(cutBy)).some((c) => c.scroll && lines.some((ln) => ln.r > c.rect.r + 2 || ln.l < c.rect.l - 2));
    if (cutBy && !it.ell && !scrolledOut) {
      // 省略号元素内部的子元素被省略号父元素裁切是预期行为
      const parentEll = (() => {
        for (let a = el.parentElement; a && a !== cutBy.el.parentElement; a = a.parentElement) if (ellipsisOf(a)) return true;
        return false;
      })();
      if (!parentEll) push("clipped", el, `被 ${cutBy.el.tagName.toLowerCase()}.${String(cutBy.el.className).split(" ").slice(0, 3).join(".")} 切掉`);
    }
    // escape / truncate：文字画到了所在单元格外
    const cell = el.closest(CELL);
    if (cell && cell !== el) {
      const c = R(cell.getBoundingClientRect());
      const out = painted.some((p) => p.r > c.r + 1.5 || p.l < c.l - 1.5);
      if (out) {
        let ellEl = null;
        for (let a = el; a && a !== cell; a = a.parentElement) if (ellipsisOf(a)) ellEl = a;
        push(ellEl ? "truncate" : "escape", el, ellEl ? "带 truncate 但没被约束住" : `超出 ${cell.tagName.toLowerCase()}`);
      }
    }
    // label-wrap：很短的标签被挤成两行
    const t = text(el);
    const tops = new Set(lines.map((ln) => Math.round(ln.t)));
    if (tops.size > 1 && t.length > 0) {
      const noSpaceToken = !/\s/.test(t) && /[A-Za-z0-9]/.test(t) && t.length <= 24;
      if (t.length <= 6 || noSpaceToken) push("label-wrap", el, `${tops.size} 行`);
      else {
        // 元素里混着长短内容（如「功能简介」+ 右侧超长作者串）时，逐个直接文字节点看：短的那段自己被折成多行也算
        for (const n of el.childNodes) {
          const nt = n.nodeType === 3 ? n.textContent.replace(/\s+/g, " ").trim() : "";
          if (!nt || nt.length > 6) continue;
          const rg = document.createRange();
          rg.selectNodeContents(n);
          const nTops = new Set([...rg.getClientRects()].filter((r) => r.width > 0.5 && r.height > 0.5).map((r) => Math.round(r.top)));
          if (nTops.size > 1) {
            push("label-wrap", el, `「${nt}」${nTops.size} 行`);
            break;
          }
        }
      }
    }
    // no-title：截断了但看不到全名
    if (it.ell && el.scrollWidth > el.clientWidth + 1 && !hasTitle(el)) warns.push({ kind: "no-title", where: describe(el) });
  }

  // overlap：同层文字两两比较
  const byLayer = new Map();
  for (const it of items) {
    const arr = byLayer.get(it.layer) || [];
    arr.push(it);
    byLayer.set(it.layer, arr);
  }
  const seen = new Set();
  for (const arr of byLayer.values()) {
    const rects = [];
    arr.forEach((it, i) => it.painted.forEach((r) => rects.push({ i, r })));
    rects.sort((a, b) => a.r.t - b.r.t);
    for (let x = 0; x < rects.length; x++) {
      const A = rects[x];
      for (let y = x + 1; y < rects.length && rects[y].r.t < A.r.b; y++) {
        const B = rects[y];
        if (A.i === B.i) continue;
        const k = inter(A.r, B.r);
        if (w(k) <= 2 || h(k) <= Math.min(h(A.r), h(B.r)) * 0.3) continue;
        const a = arr[A.i].el;
        const b = arr[B.i].el;
        if (a.contains(b) || b.contains(a)) continue;
        const key = A.i < B.i ? `${A.i}:${B.i}` : `${B.i}:${A.i}`;
        if (seen.has(key)) continue;
        // 被谁盖住：上层元素有不透明背景就看不到下面那段字
        const cx = (k.l + k.r) / 2;
        const cy = (k.t + k.b) / 2;
        const top = document.elementFromPoint(cx, cy);
        if (!top) continue;
        const over = a.contains(top) || top.contains(a) ? a : b.contains(top) || top.contains(b) ? b : null;
        if (!over) continue;
        const under = over === a ? b : a;
        let hidden = false;
        for (let p = over; p && !p.contains(under); p = p.parentElement) if (opaque(p)) hidden = true;
        if (hidden) continue;
        seen.add(key);
        a.setAttribute("data-li", "");
        b.setAttribute("data-li", "");
        issues.push({ kind: "overlap", where: describe(a), extra: `与 ${describe(b)} 重叠 ${Math.round(w(k))}×${Math.round(h(k))}` });
      }
    }
  }

  // hscroll：横向滚动条
  const docW = document.scrollingElement.scrollWidth;
  if (docW > vw + 1) issues.push({ kind: "hscroll", where: "document", extra: `${docW} > ${vw}` });
  for (const el of all) {
    if (ignored(el)) continue;
    const s = css(el);
    if (!/auto|scroll/.test(s.overflowX) || el.clientWidth === 0) continue;
    if (el.scrollWidth <= el.clientWidth + 1 || !visible(el)) continue;
    const intended = /\boverflow-(x-)?auto\b|\boverflow-(x-)?scroll\b/.test(String(el.className)) || el.hasAttribute("data-hscroll");
    if (!intended) el.setAttribute("data-li", "");
    (intended ? warns : issues).push({ kind: intended ? "hscroll-intended" : "hscroll", where: describe(el), extra: `${el.scrollWidth} > ${el.clientWidth}` });
  }

  // pill-wrap：全圆角的 flex 容器换行了（典型：absolute + left-1/2 的浮动工具条，可用宽度只有容器的一半）
  for (const el of all) {
    if (ignored(el)) continue;
    const s = css(el);
    if (!/flex/.test(s.display) || s.flexWrap !== "wrap" || s.flexDirection !== "row") continue;
    const r = el.getBoundingClientRect();
    if (r.height < 20 || parseFloat(s.borderTopLeftRadius) < Math.min(r.height / 2, 999) - 1 || !visible(el)) continue;
    const tops = new Set();
    for (const c of el.children) {
      const cr = c.getBoundingClientRect();
      if (cr.width > 0 && cr.height > 0) tops.add(Math.round(cr.top + cr.height / 2));
    }
    const rows = [...tops].sort((a, b) => a - b).filter((t, i, a) => i === 0 || t - a[i - 1] > 6);
    if (rows.length > 1) push("pill-wrap", el, `${rows.length} 行`);
  }

  // tooltip：可见提示框必须完整显示
  for (const el of document.querySelectorAll("[role=tooltip]")) {
    if (!visible(el)) continue;
    const r = R(el.getBoundingClientRect());
    if (empty(r)) continue;
    let view = { l: 0, t: 0, r: vw, b: vh };
    for (const c of clipChain(el).chain) view = inter(view, c.rect);
    if (r.l < view.l - 0.5 || r.r > view.r + 0.5 || r.t < view.t - 0.5 || r.b > view.b + 0.5) push("tooltip", el, "提示框被裁切或超出视口");
  }

  return { issues, warns, counts: { texts: items.length } };
}
