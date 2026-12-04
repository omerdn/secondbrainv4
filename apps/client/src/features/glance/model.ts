import type { Today } from "@secondbrain/api-types";

import { itemPath } from "@/lib/items";

/** One task line of the glance. */
export interface GlanceTask {
  id: string;
  title: string;
  path: string;
  overdue: boolean;
}

/** Today at a glance, for the Android widget and the macOS menu bar (T7.3.2). */
export interface Glance {
  date: string;
  routinesDone: number;
  routinesTotal: number;
  tasks: GlanceTask[];
  /** Tasks beyond `tasks`. */
  moreTasks: number;
}

/**
 * The glance of a Today screen: overdue tasks first, then today's, at most `limit`, and the
 * routines due today. Only what the Today endpoint returned, so only what the user sees (V9).
 */
export function todayGlance(today: Today, limit = 4): Glance {
  const due = [
    ...today.overdue.map((t) => ({ task: t, overdue: true })),
    ...today.upcoming
      .filter((t) => t.due_date <= today.today)
      .map((t) => ({ task: t, overdue: false })),
  ];
  const scheduled = today.routines.filter((r) => r.day.scheduled);
  return {
    date: today.today,
    routinesDone: scheduled.filter((r) => r.day.complete).length,
    routinesTotal: scheduled.length,
    tasks: due.slice(0, limit).map(({ task, overdue }) => ({
      id: task.item.id,
      title: task.item.title,
      path: itemPath(task.item.kind, task.item.id),
      overdue,
    })),
    moreTasks: Math.max(0, due.length - limit),
  };
}
