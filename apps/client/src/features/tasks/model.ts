import type { CreateTaskRequest, Task, UpdateTaskRequest } from "@secondbrain/api-types";

import { addDays, isDay } from "@/lib/dates";

export interface TaskDraft {
  title: string;
  description: string;
  startDate: string;
  dueDate: string;
}

export const emptyDraft: TaskDraft = { title: "", description: "", startDate: "", dueDate: "" };

/**
 * The due days offered with one press (design "Yeni görev"): today, tomorrow and the coming
 * Saturday, left out when it is already one of the two or today is Sunday.
 */
export function quickDueDays(
  today: string,
): { key: "today" | "tomorrow" | "weekend"; day: string }[] {
  const weekday = new Date(`${today}T00:00:00Z`).getUTCDay();
  const days: { key: "today" | "tomorrow" | "weekend"; day: string }[] = [
    { key: "today", day: today },
    { key: "tomorrow", day: addDays(today, 1) },
  ];
  if (weekday >= 1 && weekday <= 4) {
    days.push({ key: "weekend", day: addDays(today, 6 - weekday) });
  }
  return days;
}

export type DraftField = "title" | "startDate" | "dueDate";
export type DraftError = "required" | "invalidDay" | "dueBeforeStart";
export type DraftErrors = Partial<Record<DraftField, DraftError>>;

/** What is wrong with the draft, by field. Dates are optional (PRD G1). */
export function draftErrors(draft: TaskDraft): DraftErrors {
  const errors: DraftErrors = {};
  const start = draft.startDate.trim();
  const due = draft.dueDate.trim();
  if (draft.title.trim() === "") {
    errors.title = "required";
  }
  if (start !== "" && !isDay(start)) {
    errors.startDate = "invalidDay";
  }
  if (due !== "" && !isDay(due)) {
    errors.dueDate = "invalidDay";
  } else if (due !== "" && isDay(start) && due < start) {
    errors.dueDate = "dueBeforeStart";
  }
  return errors;
}

/** The subtask titles a new task is created with: blank rows dropped (G2 needs at least one). */
export function subtaskTitles(subtasks: readonly string[]): string[] {
  return subtasks.map((title) => title.trim()).filter((title) => title !== "");
}

/** The request for a new task; blank subtask rows are dropped (G2: at least one must be left). */
export function createRequest(draft: TaskDraft, subtasks: readonly string[]): CreateTaskRequest {
  const titles = subtaskTitles(subtasks);
  const description = draft.description.trim();
  const start = draft.startDate.trim();
  const due = draft.dueDate.trim();
  return {
    title: draft.title.trim(),
    ...(description === "" ? {} : { description }),
    ...(start === "" ? {} : { start_date: start }),
    ...(due === "" ? {} : { due_date: due }),
    subtasks: titles.map((title) => ({ title })),
  };
}

export function draftOf(task: Task): TaskDraft {
  return {
    title: task.item.title,
    description: task.item.description ?? "",
    startDate: task.start_date ?? "",
    dueDate: task.due_date ?? "",
  };
}

/** Only the dates that changed; a cleared field becomes `null`. `null` when nothing changed. */
export function datesPatch(task: Task, draft: TaskDraft): UpdateTaskRequest | null {
  const start = draft.startDate.trim();
  const due = draft.dueDate.trim();
  const patch: UpdateTaskRequest = {};
  if (start !== (task.start_date ?? "")) {
    patch.start_date = start === "" ? null : start;
  }
  if (due !== (task.due_date ?? "")) {
    patch.due_date = due === "" ? null : due;
  }
  return Object.keys(patch).length === 0 ? null : patch;
}

/** Whole days since the due day passed with a subtask still open; null when not late. */
export function daysLate(task: Task, today: string): number | null {
  if (task.due_date === null || task.due_date >= today) return null;
  if (task.subtasks.every((subtask) => subtask.done_at !== null)) return null;
  return Math.round((Date.parse(today) - Date.parse(task.due_date)) / 86_400_000);
}

/** "Bugüne taşı": due today, and a start that would fall after it comes along. Null when it is. */
export function moveToToday(task: Task, today: string): UpdateTaskRequest | null {
  if (task.due_date === today) return null;
  return {
    due_date: today,
    ...(task.start_date !== null && task.start_date > today ? { start_date: today } : {}),
  };
}

/** Only the item fields that changed. `null` when nothing changed. */
export function itemPatch(
  task: Task,
  draft: TaskDraft,
): { title?: string; description?: string } | null {
  const title = draft.title.trim();
  const description = draft.description.trim();
  const patch: { title?: string; description?: string } = {};
  if (title !== task.item.title) {
    patch.title = title;
  }
  if (description !== (task.item.description ?? "")) {
    patch.description = description;
  }
  return Object.keys(patch).length === 0 ? null : patch;
}
