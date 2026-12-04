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
