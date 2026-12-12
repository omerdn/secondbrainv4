import type { Routine, RoutineDay, RoutinePlanVersion, RoutineToday } from "@secondbrain/api-types";

/** Pure helpers of the routine cards (design: Rutinler, T7.8.9). */

/** The plan version in force on `today`, or the last one. */
export function currentPlan(
  versions: readonly RoutinePlanVersion[],
  today: string,
): RoutinePlanVersion | undefined {
  return (
    versions.find((v) => v.valid_from <= today && (v.valid_to === null || today <= v.valid_to)) ??
    versions.at(-1)
  );
}

/** Whether the routine still takes marks (not archived or deleted). */
export function isLive(routine: Pick<Routine, "item">): boolean {
  return routine.item.deleted_at === null && routine.item.archived_at === null;
}

/** What the page subtitle says about today across the routines planned for it. */
export type TodayState = "none" | "notStarted" | "partly" | "allDone";

export function todayState(routines: readonly Pick<RoutineToday, "day">[]): {
  state: TodayState;
  done: number;
  total: number;
} {
  const total = routines.length;
  const done = routines.filter((r) => r.day.complete).length;
  const started = routines.some((r) => r.day.done > 0);
  const state: TodayState =
    total === 0 ? "none" : done === total ? "allDone" : started ? "partly" : "notStarted";
  return { state, done, total };
}

/** How many segments to draw for a day's target; above this the count stands alone. */
export const MAX_SEGMENTS = 12;

/** Whether a +1 that turned `before` into `after` finished the day (the celebration). */
export function finishedTheDay(before: { complete: boolean }, after: { complete: boolean }) {
  return !before.complete && after.complete;
}

/** Days on the card's strip, today included (PRD R15). */
export const STRIP_DAYS = 7;

/** How a day reads on the strip: done in full, partly (R4), not at all, or not planned. */
export type StripState = "full" | "partial" | "missed" | "off";

export function stripState(
  day: Pick<RoutineDay, "scheduled" | "done" | "complete"> | undefined,
): StripState {
  if (day === undefined || !day.scheduled) {
    return "off";
  }
  if (day.complete) {
    return "full";
  }
  return day.done > 0 ? "partial" : "missed";
}
