// 原创田园风景插画（纯矢量）：季节决定配色与点缀，北京时间决定清晨/白天/傍晚/夜晚，深色模式整体压暗
import type { DayPhase, Season } from "./theme";

const SKY: Record<Exclude<DayPhase, "day">, [string, string]> = {
  dawn: ["#cfe0ef", "#fde3c8"],
  dusk: ["#e98f6a", "#f6c48e"],
  night: ["#1f2547", "#4a4470"],
};

export function Landscape({ season, phase, dark, className }: { season: Season; phase: DayPhase; dark: boolean; className?: string }) {
  const night = phase === "night";
  const lit = night || phase === "dusk";
  const deco =
    season === "spring"
      ? Array.from({ length: 9 }, (_, i) => (
          <ellipse
            key={i}
            cx={60 + ((i * 97) % 520)}
            cy={30 + ((i * 53) % 120)}
            rx={4}
            ry={2.4}
            transform={`rotate(${(i * 47) % 180} ${60 + ((i * 97) % 520)} ${30 + ((i * 53) % 120)})`}
            fill="#f3a6bd"
            opacity={0.85}
          />
        ))
      : season === "autumn"
        ? Array.from({ length: 8 }, (_, i) => (
            <path
              key={i}
              d="M0 0c3-4 8-4 9 0-1 4-6 5-9 0z"
              transform={`translate(${80 + ((i * 113) % 480)} ${40 + ((i * 61) % 110)}) rotate(${(i * 71) % 360})`}
              fill={i % 2 ? "#d9783b" : "#e8a33d"}
              opacity={0.9}
            />
          ))
        : season === "winter"
          ? Array.from({ length: 22 }, (_, i) => (
              <circle key={i} cx={20 + ((i * 89) % 580)} cy={14 + ((i * 37) % 150)} r={1.4 + (i % 3) * 0.7} fill="#ffffff" opacity={0.9} />
            ))
          : null;
  return (
    <svg viewBox="0 0 600 240" preserveAspectRatio="xMidYMax slice" className={className} aria-hidden>
      <defs>
        <linearGradient id="la-sky" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={phase === "day" ? "var(--n-sky-2)" : SKY[phase][0]} />
          <stop offset="1" stopColor={phase === "day" ? "var(--n-sky-1)" : SKY[phase][1]} />
        </linearGradient>
      </defs>
      <rect width="600" height="240" fill="url(#la-sky)" />
      {night ? (
        <>
          <circle cx="470" cy="56" r="20" fill="#f7ecc8" />
          <circle cx="480" cy="50" r="18" fill={SKY.night[0]} />
          {Array.from({ length: 18 }, (_, i) => (
            <circle key={i} cx={(i * 131) % 600} cy={10 + ((i * 47) % 100)} r={i % 4 === 0 ? 1.6 : 1} fill="#fff8dd" opacity={0.8} />
          ))}
        </>
      ) : (
        <circle cx="468" cy={phase === "day" ? 60 : 112} r="26" fill={phase === "day" ? "#fff6dc" : "#ffd8a0"} opacity={0.95} />
      )}
      {/* 远山 */}
      <path d="M0 150 Q 90 108 180 140 T 360 128 T 600 132 V240 H0Z" fill="var(--n-hill-1)" opacity={0.9} />
      {/* 农舍 */}
      <g transform="translate(372 116)">
        <path d="M0 40 L30 14 L60 40 Z" fill="var(--n-wood)" />
        <rect x="6" y="38" width="48" height="34" rx="2" fill={dark ? "#3a2c21" : "#f3e2c4"} />
        <rect x="24" y="50" width="12" height="22" rx="1.5" fill="var(--n-wood)" />
        <rect x="10" y="46" width="9" height="9" rx="1.5" fill={lit ? "#ffd27a" : "#a9c9d9"} />
        <rect x="41" y="46" width="9" height="9" rx="1.5" fill={lit ? "#ffd27a" : "#a9c9d9"} />
        <rect x="44" y="18" width="7" height="14" fill="var(--n-wood)" />
      </g>
      {/* 近丘 */}
      <path d="M0 176 Q 120 150 250 170 T 600 162 V240 H0Z" fill="var(--n-hill-2)" />
      {/* 树 */}
      {[56, 108, 300, 520, 556].map((x, i) => (
        <g key={x} transform={`translate(${x} ${166 - (i % 2) * 6})`}>
          <rect x="-2" y="6" width="4" height="14" fill="var(--n-hill-3)" />
          <circle cx="0" cy="0" r={12 + (i % 3) * 3} fill="var(--n-hill-3)" />
        </g>
      ))}
      {/* 田垄 */}
      <path d="M0 206 Q 160 190 330 204 T 600 198 V240 H0Z" fill="var(--n-hill-3)" opacity={0.85} />
      {[0, 1, 2, 3].map((i) => (
        <path key={i} d={`M${40 + i * 22} 232 Q ${150 + i * 30} 214 ${260 + i * 40} 222`} stroke="var(--n-hill-2)" strokeWidth={2} fill="none" opacity={0.6} />
      ))}
      {deco}
      {dark && <rect width="600" height="240" fill="#0d0a07" opacity={0.38} />}
    </svg>
  );
}
