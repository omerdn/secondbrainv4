/**
 * The account date format (PRD UX9, T7.7.10): how a calendar day is written and read. Days stay
 * `YYYY-MM-DD` inside the app; only what the user sees and types follows the format. Pure.
 */
import type { DateFormat } from "@secondbrain/api-types";

export const DATE_FORMATS: readonly DateFormat[] = [
  "dd.mm.yyyy",
  "yyyy.mm.dd",
  "mm/dd/yyyy",
  "yyyy-mm-dd",
];

export const DEFAULT_DATE_FORMAT: DateFormat = "dd.mm.yyyy";

type Part = "d" | "m" | "y";

const LENGTH: Record<Part, number> = { d: 2, m: 2, y: 4 };

/** The order of the parts and the separator between them. */
function layout(format: DateFormat): { order: Part[]; separator: string } {
  switch (format) {
    case "yyyy.mm.dd":
      return { order: ["y", "m", "d"], separator: "." };
    case "mm/dd/yyyy":
      return { order: ["m", "d", "y"], separator: "/" };
    case "yyyy-mm-dd":
      return { order: ["y", "m", "d"], separator: "-" };
    default:
      return { order: ["d", "m", "y"], separator: "." };
  }
}

const ISO = /^(\d{4})-(\d{2})-(\d{2})$/;

/** Whether `year-month-day` is a real calendar day. */
function realDay(year: number, month: number, day: number): boolean {
  if (year < 1 || month < 1 || month > 12 || day < 1) return false;
  const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
  return day <= last;
}

const pad = (n: number, length: number) => String(n).padStart(length, "0");

/** `day` (`YYYY-MM-DD`) written in `format`; anything that is not a day comes back unchanged. */
export function formatDayAs(day: string, format: DateFormat): string {
  const match = ISO.exec(day);
  if (match === null) return day;
  const parts: Record<Part, string> = { y: match[1]!, m: match[2]!, d: match[3]! };
  const { order, separator } = layout(format);
  return order.map((part) => parts[part]).join(separator);
}

/**
 * The day the user wrote in `format`, as `YYYY-MM-DD`; `null` when it is not complete or not a
 * real day (e.g. 31.02.2026). Any non-digit counts as a separator, so 6.12.2026 also reads.
 */
export function parseDayAs(text: string, format: DateFormat): string | null {
  const trimmed = text.trim();
  if (ISO.test(trimmed) && format === "yyyy-mm-dd") return realIso(trimmed);
  const { order } = layout(format);
  const groups = trimmed.split(/\D+/).filter((g) => g !== "");
  let values: Record<Part, number>;
  if (groups.length === 3) {
    const lengthsFit = order.every((part, i) => {
      const g = groups[i]!;
      return part === "y" ? g.length === 4 : g.length >= 1 && g.length <= 2;
    });
    if (!lengthsFit) return null;
    values = { d: 0, m: 0, y: 0 };
    order.forEach((part, i) => {
      values[part] = Number(groups[i]);
    });
  } else if (groups.length === 1 && groups[0]!.length === 8) {
    const digits = groups[0]!;
    values = { d: 0, m: 0, y: 0 };
    let at = 0;
    for (const part of order) {
      values[part] = Number(digits.slice(at, at + LENGTH[part]));
      at += LENGTH[part];
    }
  } else {
    return null;
  }
  if (!realDay(values.y, values.m, values.d)) return null;
  return `${pad(values.y, 4)}-${pad(values.m, 2)}-${pad(values.d, 2)}`;
}

function realIso(iso: string): string | null {
  const match = ISO.exec(iso)!;
  return realDay(Number(match[1]), Number(match[2]), Number(match[3])) ? iso : null;
}

/**
 * What the field shows while the user types: at most eight digits, with the separators put in as
 * soon as the next part starts. A pasted `YYYY-MM-DD` day is rewritten in the format.
 */
export function maskDayAs(text: string, format: DateFormat): string {
  const trimmed = text.trim();
  if (ISO.test(trimmed) && realIso(trimmed) !== null) return formatDayAs(trimmed, format);
  const digits = trimmed.replace(/\D/g, "").slice(0, 8);
  const { order, separator } = layout(format);
  let out = "";
  let at = 0;
  for (const part of order) {
    if (at >= digits.length) break;
    if (at > 0) out += separator;
    out += digits.slice(at, at + LENGTH[part]);
    at += LENGTH[part];
  }
  return out;
}

/** Whether the field holds all eight digits, so a failed parse is a wrong day, not an unfinished one. */
export function isComplete(text: string): boolean {
  return text.replace(/\D/g, "").length >= 8;
}

/**
 * The days of `month` (`YYYY-MM`) as weeks starting on Monday; days of the neighbouring months
 * are `null`.
 */
export function monthGrid(month: string): (string | null)[][] {
  const [year, mon] = month.split("-").map(Number) as [number, number];
  const first = new Date(Date.UTC(year, mon - 1, 1));
  const days = new Date(Date.UTC(year, mon, 0)).getUTCDate();
  const lead = (first.getUTCDay() + 6) % 7;
  const cells: (string | null)[] = Array.from({ length: lead }, () => null);
  for (let d = 1; d <= days; d += 1) cells.push(`${month}-${pad(d, 2)}`);
  while (cells.length % 7 !== 0) cells.push(null);
  const weeks: (string | null)[][] = [];
  for (let i = 0; i < cells.length; i += 7) weeks.push(cells.slice(i, i + 7));
  return weeks;
}

/** The device's calendar day of an instant (`2026-12-06T09:00:00Z`), as `YYYY-MM-DD`. */
export function localDayOf(instant: string | Date): string {
  const date = typeof instant === "string" ? new Date(instant) : instant;
  return `${pad(date.getFullYear(), 4)}-${pad(date.getMonth() + 1, 2)}-${pad(date.getDate(), 2)}`;
}

/** An instant as the device's day in `format`, e.g. "27.12.2026". */
export function formatInstantDay(instant: string | Date, format: DateFormat): string {
  return formatDayAs(localDayOf(instant), format);
}

/** An instant as the device's day in `format` and the time in the language, e.g. "06.12.2026 09:30". */
export function formatMoment(instant: string | Date, format: DateFormat, locale: string): string {
  const date = typeof instant === "string" ? new Date(instant) : instant;
  const time = date.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
  return `${formatInstantDay(date, format)} ${time}`;
}
