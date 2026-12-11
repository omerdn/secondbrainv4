import type { Item, Today } from "@secondbrain/api-types";

import { keepTagged } from "@/lib/tag-filter";

/** Pure helpers of the Today screen (PRD H1-H6). */

/** A 0..1 ratio as a whole percent. */
export function percent(ratio: number): number {
  return Number.isFinite(ratio) ? Math.round(ratio * 100) : 0;
}

/** Days from `today` to `day` (negative in the past); both `YYYY-MM-DD`. */
export function daysFrom(today: string, day: string): number {
  const ms = Date.parse(`${day}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`);
  return Math.round(ms / 86_400_000);
}

/** Whether a forgotten threshold typed in a field is valid: whole days, 1 to 365. */
export function parseThreshold(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d{1,3}$/.test(trimmed)) return null;
  const days = Number(trimmed);
  return days >= 1 && days <= 365 ? days : null;
}

/**
 * Today narrowed by the top strip (E6): every list keeps only items in `ids`; the work session
 * glance is not an item list and stays. With no filter, `today` itself.
 */
export function filterToday(today: Today, ids: ReadonlySet<string> | null): Today {
  if (ids === null) return today;
  const byItem = (entry: { item: Item }) => entry.item.id;
  return {
    ...today,
    routines: keepTagged(today.routines, ids, byItem),
    overdue: keepTagged(today.overdue, ids, byItem),
    upcoming: keepTagged(today.upcoming, ids, byItem),
    goals: keepTagged(today.goals, ids, byItem),
    forgotten: keepTagged(today.forgotten, ids, (item) => item.id),
    resume: keepTagged(today.resume, ids, byItem),
  };
}

/** Which greeting fits the hour (design: Bugün): morning 05–12, day 12–18, evening otherwise. */
export function greetingOf(hour: number): "morning" | "day" | "evening" {
  if (hour >= 5 && hour < 12) return "morning";
  if (hour >= 12 && hour < 18) return "day";
  return "evening";
}

/** The first word of a display name, for the greeting ("Ömer Dindar" → "Ömer"). */
export function firstName(name: string): string {
  return name.trim().split(/\s+/)[0] ?? "";
}

/**
 * The day's progress on the hero ring: today's routines and the overdue tasks are the work;
 * a routine counts once complete. Overdue tasks leave the list when done, so they never count
 * as done here.
 */
export function dayProgress(today: Pick<Today, "routines" | "overdue">): {
  done: number;
  total: number;
} {
  const done = today.routines.filter((r) => r.day.complete).length;
  return { done, total: today.routines.length + today.overdue.length };
}

/** What the one-line summary under the greeting says. */
export type SummaryKind = "both" | "routines" | "tasks" | "done" | "empty";

export function summaryOf(today: Pick<Today, "routines" | "overdue">): {
  kind: SummaryKind;
  routines: number;
  tasks: number;
} {
  const routines = today.routines.filter((r) => !r.day.complete).length;
  const tasks = today.overdue.length;
  const kind: SummaryKind =
    routines > 0 && tasks > 0
      ? "both"
      : routines > 0
        ? "routines"
        : tasks > 0
          ? "tasks"
          : today.routines.length > 0
            ? "done"
            : "empty";
  return { kind, routines, tasks };
}

/** "Cuma, 11 Aralık" from `YYYY-MM-DD`, with the catalog's day and month names. */
export function longDay(
  day: string,
  weekdays: readonly string[],
  months: readonly string[],
): string {
  const [y, m, d] = day.split("-").map(Number) as [number, number, number];
  const weekday = new Date(Date.UTC(y, m - 1, d)).getUTCDay();
  return `${weekdays[weekday] ?? ""}, ${d} ${months[m - 1] ?? ""}`;
}
