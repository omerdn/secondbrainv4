import type { Calendar, Item } from "@secondbrain/api-types";

import { keepTagged } from "@/lib/tag-filter";

import { addDays } from "@/lib/dates";

/**
 * Calendar arithmetic (PRD C1, T2.7.4). Days are `YYYY-MM-DD` strings; weeks start on Monday.
 * Everything here is pure, so the views only lay out what these return.
 */

export type CalendarView = "day" | "week" | "month";
export const VIEWS: readonly CalendarView[] = ["day", "week", "month"];

const parse = (day: string) => new Date(`${day}T00:00:00Z`);
const format = (date: Date) => date.toISOString().slice(0, 10);

/** 0 for Monday … 6 for Sunday. */
export function weekday(day: string): number {
  return (parse(day).getUTCDay() + 6) % 7;
}

/** The Monday of `day`'s week. */
export function startOfWeek(day: string): string {
  return addDays(day, -weekday(day));
}

/** The first day of `day`'s month. */
export function startOfMonth(day: string): string {
  return `${day.slice(0, 7)}-01`;
}

/** The last day of `day`'s month. */
export function endOfMonth(day: string): string {
  const date = parse(startOfMonth(day));
  date.setUTCMonth(date.getUTCMonth() + 1);
  date.setUTCDate(0);
  return format(date);
}

/** The days a view shows around `anchor`, both ends included; a month is whole weeks. */
export function rangeFor(view: CalendarView, anchor: string): { from: string; to: string } {
  switch (view) {
    case "day":
      return { from: anchor, to: anchor };
    case "week": {
      const from = startOfWeek(anchor);
      return { from, to: addDays(from, 6) };
    }
    case "month": {
      const from = startOfWeek(startOfMonth(anchor));
      const last = endOfMonth(anchor);
      return { from, to: addDays(last, 6 - weekday(last)) };
    }
  }
}

/** The anchor one step back (`-1`) or forward (`1`); a month step lands on the 1st. */
export function shift(view: CalendarView, anchor: string, step: -1 | 1): string {
  switch (view) {
    case "day":
      return addDays(anchor, step);
    case "week":
      return addDays(anchor, 7 * step);
    case "month": {
      const date = parse(startOfMonth(anchor));
      date.setUTCMonth(date.getUTCMonth() + step);
      return format(date);
    }
  }
}

/** Every day of `from..=to`. */
export function daysOf(from: string, to: string): string[] {
  const days: string[] = [];
  for (let day = from; day <= to; day = addDays(day, 1)) days.push(day);
  return days;
}

/** The rows of a month grid: weeks of seven days. */
export function weeksOf(from: string, to: string): string[][] {
  const days = daysOf(from, to);
  const weeks: string[][] = [];
  for (let i = 0; i < days.length; i += 7) weeks.push(days.slice(i, i + 7));
  return weeks;
}

/** What a day holds. */
export type EntryKind = "routine" | "taskStart" | "taskDue" | "taskOn" | "goalStart" | "goalEnd";

export interface Entry {
  key: string;
  kind: EntryKind;
  item: Item;
  /** A task whose subtasks are all done. */
  done: boolean;
}

const ORDER: Record<EntryKind, number> = {
  taskDue: 0,
  taskOn: 1,
  taskStart: 2,
  routine: 3,
  goalStart: 4,
  goalEnd: 5,
};

/**
 * The entries of each day of `from..=to`: a routine on each occurrence, a task on its start and
 * due days (one entry when they are the same or one is missing), a goal on its first and last
 * day. Goals running through a day are listed apart ({@link goalsOn}).
 */
export function entriesByDay(calendar: Calendar, from: string, to: string): Map<string, Entry[]> {
  const days = new Map<string, Entry[]>(daysOf(from, to).map((day) => [day, []]));
  const add = (day: string | null, kind: EntryKind, item: Item, done = false) => {
    if (day === null) return;
    days.get(day)?.push({ key: `${kind}:${item.id}:${day}`, kind, item, done });
  };
  for (const routine of calendar.routines) {
    for (const date of routine.dates) add(date, "routine", routine.item);
  }
  for (const task of calendar.tasks) {
    const { start_date: start, due_date: due, done } = task;
    if (start !== null && due !== null && start !== due) {
      add(start, "taskStart", task.item, done);
      add(due, "taskDue", task.item, done);
    } else {
      add(due ?? start, due !== null ? "taskDue" : "taskOn", task.item, done);
    }
  }
  for (const goal of calendar.goals) {
    add(goal.start_date, "goalStart", goal.item);
    if (goal.end_date !== goal.start_date) add(goal.end_date, "goalEnd", goal.item);
  }
  for (const entries of days.values()) {
    entries.sort(
      (a, b) =>
        ORDER[a.kind] - ORDER[b.kind] ||
        a.item.title.localeCompare(b.item.title) ||
        a.item.id.localeCompare(b.item.id),
    );
  }
  return days;
}

/** The goals whose range holds `day`. */
export function goalsOn(calendar: Calendar, day: string): Item[] {
  return calendar.goals
    .filter((goal) => goal.start_date <= day && day <= goal.end_date)
    .map((goal) => goal.item);
}

/** Something that runs through a day or a range without starting or ending in it. */
export interface Running {
  kind: "task" | "goal";
  item: Item;
  done: boolean;
}

const byTitle = (a: Running, b: Running) =>
  a.kind.localeCompare(b.kind) ||
  a.item.title.localeCompare(b.item.title) ||
  a.item.id.localeCompare(b.item.id);

/**
 * Tasks and goals that start before `from` and end after `to`: no day of the range shows
 * them, so the views list them apart (C1).
 */
export function runningThrough(calendar: Calendar, from: string, to: string): Running[] {
  const tasks: Running[] = calendar.tasks
    .filter((t) => t.start_date !== null && t.due_date !== null)
    .filter((t) => (t.start_date ?? "") < from && (t.due_date ?? "") > to)
    .map((t) => ({ kind: "task", item: t.item, done: t.done }));
  const goals: Running[] = calendar.goals
    .filter((g) => g.start_date < from && g.end_date > to)
    .map((g) => ({ kind: "goal", item: g.item, done: false }));
  return [...tasks, ...goals].sort(byTitle);
}

/** Tasks between their start and due day on `day`, and goals whose range holds `day`. */
export function runningOn(calendar: Calendar, day: string): Running[] {
  const tasks: Running[] = calendar.tasks
    .filter((t) => t.start_date !== null && t.due_date !== null)
    .filter((t) => (t.start_date ?? "") < day && day < (t.due_date ?? ""))
    .map((t) => ({ kind: "task", item: t.item, done: t.done }));
  const goals: Running[] = goalsOn(calendar, day).map((item) => ({
    kind: "goal",
    item,
    done: false,
  }));
  return [...tasks, ...goals].sort(byTitle);
}

/** The calendar narrowed by the top strip (E6). With no filter, `calendar` itself. */
export function filterCalendar(calendar: Calendar, ids: ReadonlySet<string> | null): Calendar {
  if (ids === null) return calendar;
  const byItem = (entry: { item: { id: string } }) => entry.item.id;
  return {
    ...calendar,
    tasks: keepTagged(calendar.tasks, ids, byItem),
    routines: keepTagged(calendar.routines, ids, byItem),
    goals: keepTagged(calendar.goals, ids, byItem),
  };
}
