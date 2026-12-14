// 方向 A · 原创手绘感图标（24×24，描边略带手作抖动；不含任何游戏官方素材）
import type { SVGProps } from "react";

type P = SVGProps<SVGSVGElement> & { size?: number };

function Base({ size = 20, children, ...rest }: P) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
      {...rest}
    >
      {children}
    </svg>
  );
}

/** 小木屋（首页） */
export const IcHome = (p: P) => (
  <Base {...p}>
    <path d="M3.4 11.2 12.1 4.1l8.6 7.2" />
    <path d="M5.3 9.9v9.4c0 .5.4.8.9.8h11.7c.5 0 .8-.4.8-.9V9.8" />
    <path d="M10 20.1v-4.6c0-.6.4-1 1-1h2.1c.6 0 1 .4 1 1v4.6" />
    <path d="M16.6 6.4V4.3h1.9v3.7" />
  </Base>
);
/** 种子袋（我的模组） */
export const IcSeeds = (p: P) => (
  <Base {...p}>
    <path d="M7.2 6.6c-.3 4.3-1.6 7.6-1.5 10.6.1 2 1.3 3 3 3h6.7c1.7 0 2.9-1 3-3 .1-3-1.2-6.3-1.5-10.6" />
    <path d="M6.6 6.7c1.6-.6 3.4-.9 5.4-.9s3.8.3 5.4.9" />
    <path d="M8.4 4.1c1 .7 2.2 1.1 3.6 1.1s2.6-.4 3.6-1.1" />
    <path d="M12 16.6c0-2 .2-3.3 1.6-4.4M12 14.3c-.2-1.2-1-2-2.3-2.3" />
  </Base>
);
/** 指南针 + 叶（发现新模组） */
export const IcCompass = (p: P) => (
  <Base {...p}>
    <circle cx="12" cy="12" r="8.6" />
    <path d="m15.4 8.5-2 5.1-4.8 1.9 2-5z" />
    <path d="M12 3.4v1.4M12 19.2v1.4M3.4 12h1.4M19.2 12h1.4" />
  </Base>
);
/** 洒水壶（更新与安装） */
export const IcCan = (p: P) => (
  <Base {...p}>
    <path d="M5.2 9.6h9.4l-.6 8.8c0 .9-.7 1.5-1.6 1.5H7.4c-.9 0-1.6-.6-1.6-1.5z" />
    <path d="M14.4 11.3 20 7.6l.8 1.2-5.9 5.2" />
    <path d="M7.3 9.5c0-2 1.2-3.5 2.6-3.5s2.6 1.5 2.6 3.5" />
    <path d="M20.2 5.3l.6-1M21.6 6.6l1-.4" />
  </Base>
);
/** 急救包（问题修复） */
export const IcAid = (p: P) => (
  <Base {...p}>
    <rect x="3.6" y="7" width="16.8" height="12.6" rx="2.6" />
    <path d="M9.2 7V5.4c0-.6.4-1 1-1h3.6c.6 0 1 .4 1 1V7" />
    <path d="M12 10.4v5.8M9.1 13.3h5.8" />
  </Base>
);
/** 日历卷轴（玩法方案） */
export const IcScroll = (p: P) => (
  <Base {...p}>
    <path d="M6.4 4.2h11.3c1 0 1.8.8 1.8 1.8v1.4h-3" />
    <path d="M16.5 7.3v11.2c0 1-.8 1.8-1.8 1.8H5.9c-1 0-1.9-.8-1.9-1.9v-1h9.6v1.1c0 1 .8 1.8 1.8 1.8" />
    <path d="M6.4 4.2c-1 0-1.8.8-1.8 1.8v11.4" />
    <path d="M8 9h5.4M8 12.2h4" />
  </Base>
);
/** 对话气泡「中」（汉化中心） */
export const IcZh = (p: P) => (
  <Base {...p}>
    <path d="M4.2 6.6c0-1.3 1-2.3 2.3-2.3h11c1.3 0 2.3 1 2.3 2.3v7.3c0 1.3-1 2.3-2.3 2.3h-6.2l-4.2 3.6v-3.6h-.6c-1.3 0-2.3-1-2.3-2.3z" />
    <rect x="9" y="7.6" width="6" height="3.6" rx=".6" />
    <path d="M12 6.4v7" />
  </Base>
);
/** 沙漏（后悔药） */
export const IcHourglass = (p: P) => (
  <Base {...p}>
    <path d="M6.6 3.8h10.8M6.6 20.2h10.8" />
    <path d="M7.7 4c.1 3.5 1.6 5.5 4.3 8 2.7-2.5 4.2-4.5 4.3-8" />
    <path d="M7.7 20c.1-3.5 1.6-5.5 4.3-8 2.7 2.5 4.2 4.5 4.3 8" />
    <path d="M10 18.3c.7-.6 1.3-.9 2-.9s1.3.3 2 .9" />
  </Base>
);
/** 齿轮（设置） */
export const IcGear = (p: P) => (
  <Base {...p}>
    <circle cx="12" cy="12" r="3" />
    <path d="M12 2.9v2.4M12 18.7v2.4M21.1 12h-2.4M5.3 12H2.9M18.4 5.6l-1.7 1.7M7.3 16.7l-1.7 1.7M18.4 18.4l-1.7-1.7M7.3 7.3 5.6 5.6" />
    <circle cx="12" cy="12" r="6.6" />
  </Base>
);
/** 樱花（春） */
export const IcBlossom = (p: P) => (
  <Base {...p}>
    <path d="M12 9.6c-1.3-2.6-.8-4.9 0-5.9.8 1 1.3 3.3 0 5.9z" />
    <path d="M14.3 11.3c2.6-1.3 4.9-.8 5.9 0-1 .8-3.3 1.3-5.9 0z" />
    <path d="M13.4 14.1c1.4 2.6 1 4.8.3 5.9-1-.8-1.6-3.1-.3-5.9z" />
    <path d="M10.6 14.1c-1.4 2.6-1 4.8-.3 5.9 1-.8 1.6-3.1.3-5.9z" />
    <path d="M9.7 11.3c-2.6-1.3-4.9-.8-5.9 0 1 .8 3.3 1.3 5.9 0z" />
    <circle cx="12" cy="12" r="1.2" />
  </Base>
);
/** 太阳（夏） */
export const IcSun = (p: P) => (
  <Base {...p}>
    <circle cx="12" cy="12" r="4" />
    <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4" />
  </Base>
);
/** 枫叶（秋） */
export const IcMaple = (p: P) => (
  <Base {...p}>
    <path d="M12 20.6v-5.2" />
    <path d="M12 15.4 7 16.6l.9-2.2-4-3.2 1.9-.5-.8-2.9 3 1 .6-1.6 2.2 2.4-.6-5.3 1.8 1.2L12 3l1 2.5 1.8-1.2-.6 5.3 2.2-2.4.6 1.6 3-1-.8 2.9 1.9.5-4 3.2.9 2.2z" />
  </Base>
);
/** 雪花（冬） */
export const IcSnow = (p: P) => (
  <Base {...p}>
    <path d="M12 3v18M4.2 7.5l15.6 9M4.2 16.5l15.6-9" />
    <path d="M9.8 4.6 12 6.5l2.2-1.9M9.8 19.4 12 17.5l2.2 1.9M4.6 10.2l2.8-.6-.9-2.7M19.4 13.8l-2.8.6.9 2.7M4.6 13.8l2.8.6-.9 2.7M19.4 10.2l-2.8-.6.9-2.7" />
  </Base>
);
/** 萌芽（品牌） */
export const IcSprout = (p: P) => (
  <Base {...p}>
    <path d="M12 20.4v-8.1" />
    <path d="M12 12.6c-.3-3.6-2.7-5.9-7-5.9.1 3.9 2.6 6.1 7 5.9z" />
    <path d="M12 10.9c.4-3.4 2.7-5.6 6.9-5.6-.1 3.8-2.6 5.8-6.9 5.6z" />
    <path d="M7.4 20.6h9.2" />
  </Base>
);
