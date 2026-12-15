/** 统一的北京时间（Asia/Shanghai, UTC+8）、字节与耗时格式化。 */

const TZ = "Asia/Shanghai";

/** 解析 ISO-8601 时间：无时区后缀的字符串按 UTC 处理（契约：ISO-8601 UTC）。 */
export function parseTime(value: string | number | null | undefined): Date | null {
  if (value === null || value === undefined || value === "") return null;
  if (typeof value === "number") return new Date(value < 1e12 ? value * 1000 : value);
  let s = value.trim();
  if (/^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?$/.test(s)) s = s.replace(" ", "T") + "Z";
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? null : d;
}

const fullFmt = new Intl.DateTimeFormat("zh-CN", {
  timeZone: TZ,
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",
});

function parts(d: Date): Record<string, string> {
  const out: Record<string, string> = {};
  for (const p of fullFmt.formatToParts(d)) out[p.type] = p.value;
  return out;
}

/** 2026-12-14 17:30:00（北京时间） */
export function formatBeijing(value: string | number | null | undefined, fallback = "—"): string {
  const d = parseTime(value);
  if (!d) return fallback;
  const p = parts(d);
  return `${p.year}-${p.month}-${p.day} ${p.hour}:${p.minute}:${p.second}`;
}

/** 12-14 17:30（北京时间） */
export function formatBeijingShort(value: string | number | null | undefined, fallback = "—"): string {
  const d = parseTime(value);
  if (!d) return fallback;
  const p = parts(d);
  return `${p.month}-${p.day} ${p.hour}:${p.minute}`;
}

/** 2026-12-14（北京时间） */
export function formatBeijingDate(value: string | number | null | undefined, fallback = "—"): string {
  const d = parseTime(value);
  if (!d) return fallback;
  const p = parts(d);
  return `${p.year}-${p.month}-${p.day}`;
}

/** 17:30:05（北京时间） */
export function formatBeijingClock(value: string | number | null | undefined, fallback = "—"): string {
  const d = parseTime(value);
  if (!d) return fallback;
  const p = parts(d);
  return `${p.hour}:${p.minute}:${p.second}`;
}

export function formatRelative(value: string | number | null | undefined, fallback = "从未"): string {
  const d = parseTime(value);
  if (!d) return fallback;
  const diff = (Date.now() - d.getTime()) / 1000;
  if (diff < 60) return "刚刚";
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  if (diff < 86400 * 30) return `${Math.floor(diff / 86400)} 天前`;
  if (diff < 86400 * 365) return `${Math.floor(diff / 86400 / 30)} 个月前`;
  return `${Math.floor(diff / 86400 / 365)} 年前`;
}

export function formatBytes(n: number | null | undefined): string {
  if (n === null || n === undefined || Number.isNaN(n)) return "—";
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v >= 100 ? 0 : v >= 10 ? 1 : 2)} ${units[i]}`;
}

export function formatNumber(n: number | null | undefined): string {
  if (n === null || n === undefined) return "—";
  return n.toLocaleString("zh-CN");
}

/** 840ms / 1.2s / 2分05秒 */
export function formatMs(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return "—";
  if (ms < 1000) return `${Math.round(ms)}ms`;
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(s < 10 ? 2 : 1)}s`;
  const m = Math.floor(s / 60);
  return `${m}分${String(Math.round(s % 60)).padStart(2, "0")}秒`;
}

export function formatPct(v: number | null | undefined, digits = 0): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  return `${v.toFixed(digits)}%`;
}

export function cx(...classes: (string | false | null | undefined | 0)[]): string {
  return classes.filter(Boolean).join(" ");
}

export function nexusModUrl(id: string | null | undefined): string | null {
  if (!id) return null;
  return `https://www.nexusmods.com/stardewvalley/mods/${id}`;
}

export function pluralCount(n: number, unit: string): string {
  return `${formatNumber(n)} ${unit}`;
}

/** 给 title 属性用：只有纯文本（字符串 / 数字）才能当悬停提示，其他 ReactNode 返回 undefined */
export function textTitle(n: unknown): string | undefined {
  return typeof n === "string" || typeof n === "number" ? String(n) : undefined;
}
