/** Goal forms and links (PRD D1-D3, T2.3.3). Pure; days are `YYYY-MM-DD` strings. */
import type {
  CreateGoalRequest,
  Goal,
  GoalLink,
  Item,
  ItemFilter,
  UpdateGoalRequest,
} from "@secondbrain/api-types";

import { isDay } from "@/lib/dates";

/** Kinds that can be linked to a goal; pages are shown but never count (D2). */
export const LINKABLE_KINDS = ["task", "routine", "tracker", "page"] as const;
export const CONTRIBUTING_KINDS: readonly string[] = ["task", "routine", "tracker"];

export interface GoalForm {
  title: string;
  description: string;
  startDate: string;
  endDate: string;
}

export const emptyGoalForm: GoalForm = { title: "", description: "", startDate: "", endDate: "" };

export type GoalField = "title" | "startDate" | "endDate";
export type GoalError = "required" | "invalidDay" | "endBeforeStart";
export type GoalErrors = Partial<Record<GoalField, GoalError>>;

/** What is wrong with the dates; both are required and the end is not before the start (D1). */
export function dateErrors(startDate: string, endDate: string): GoalErrors {
  const errors: GoalErrors = {};
  const start = startDate.trim();
  const end = endDate.trim();
  if (start === "") {
    errors.startDate = "required";
  } else if (!isDay(start)) {
    errors.startDate = "invalidDay";
  }
  if (end === "") {
    errors.endDate = "required";
  } else if (!isDay(end)) {
    errors.endDate = "invalidDay";
  } else if (isDay(start) && end < start) {
    errors.endDate = "endBeforeStart";
  }
  return errors;
}

/** What is wrong with the form; both dates are required (D1). */
export function goalErrors(form: GoalForm): GoalErrors {
  return {
    ...(form.title.trim() === "" ? { title: "required" as const } : {}),
    ...dateErrors(form.startDate, form.endDate),
  };
}

/**
 * The dates request after creation (D7): only the dates that changed, or `null` while they have
 * errors or nothing changed.
 */
export function datesRequest(
  current: { start_date: string; end_date: string },
  startDate: string,
  endDate: string,
): UpdateGoalRequest | null {
  if (Object.keys(dateErrors(startDate, endDate)).length > 0) {
    return null;
  }
  const start = startDate.trim();
  const end = endDate.trim();
  const request: UpdateGoalRequest = {
    ...(start === current.start_date ? {} : { start_date: start }),
    ...(end === current.end_date ? {} : { end_date: end }),
  };
  return Object.keys(request).length === 0 ? null : request;
}

/** The create request, or `null` while the form has errors. */
export function goalRequest(form: GoalForm): CreateGoalRequest | null {
  if (Object.keys(goalErrors(form)).length > 0) {
    return null;
  }
  const description = form.description.trim();
  return {
    title: form.title.trim(),
    start_date: form.startDate.trim(),
    end_date: form.endDate.trim(),
    ...(description === "" ? {} : { description }),
  };
}

/** Items that could still be linked: linkable kinds, not in the trash or linked, matching `query`. */
export function linkCandidates(
  items: readonly Item[],
  links: readonly GoalLink[],
  query: string,
): Item[] {
  const linked = new Set(links.map((link) => link.item.id));
  const needle = query.trim().toLocaleLowerCase();
  return items.filter(
    (item) =>
      (LINKABLE_KINDS as readonly string[]).includes(item.kind) &&
      item.deleted_at === null &&
      !linked.has(item.id) &&
      (needle === "" || item.title.toLocaleLowerCase().includes(needle)),
  );
}

/** Kinds chosen while creating a goal, each in its own optional step (T7.7.25). */
export const PICK_KINDS = ["task", "routine", "tracker"] as const;
export type PickKind = (typeof PICK_KINDS)[number];

export interface PickedItem {
  id: string;
  title: string;
}

export type GoalPicks = Record<PickKind, PickedItem[]>;

export const emptyPicks: GoalPicks = { task: [], routine: [], tracker: [] };

/**
 * What a new goal may take (D8): a personal goal has only its owner on it, so only items nobody
 * else sees link without refusal (K1); a team goal follows the team rules, so the team's items.
 */
export function pickFilter(kind: PickKind, teamId: string | null): ItemFilter {
  return teamId === null
    ? { kinds: [kind], unshared: true }
    : { kinds: [kind], team_ids: [teamId] };
}

/** `item` chosen or, when it already was, left out again. */
export function togglePick(picks: GoalPicks, kind: PickKind, item: PickedItem): GoalPicks {
  const chosen = picks[kind];
  return {
    ...picks,
    [kind]: chosen.some((pick) => pick.id === item.id)
      ? chosen.filter((pick) => pick.id !== item.id)
      : [...chosen, { id: item.id, title: item.title }],
  };
}

/** Every chosen item, in step order, once each. */
export function pickedIds(picks: GoalPicks): string[] {
  return [...new Set(PICK_KINDS.flatMap((kind) => picks[kind].map((pick) => pick.id)))];
}

/**
 * Each counting link's share of the goal: every item weighs the same (D3), so it is `1 / n` over
 * the `n` items that count. Pages take none (D2).
 */
export function equalShares(links: readonly GoalLink[]): Map<string, number> {
  const counting = links.filter((link) => link.contributes);
  return new Map(counting.map((link) => [link.item.id, 1 / counting.length]));
}

/** `share` (0 to 1) as a whole percentage. */
export function percent(share: number): number {
  return Math.round(Math.min(Math.max(share, 0), 10) * 100);
}

/** How the pace reads (D4): ahead of or on plan, a little behind, or well behind. */
export type PaceTone = "ahead" | "onTrack" | "behind";

export function paceTone(pace: number): PaceTone {
  if (pace >= 1) {
    return "ahead";
  }
  return pace >= 0.8 ? "onTrack" : "behind";
}

/**
 * Which tab of the Goals page a goal sits on (design: Hedefler): completed once marked done
 * (D11), whatever its dates; otherwise running until its end day.
 */
export type GoalPhase = "running" | "completed" | "ended";

export function goalPhase(goal: Pick<Goal, "end_date" | "completed_at">, today: string): GoalPhase {
  if (goal.completed_at !== null) {
    return "completed";
  }
  return goal.end_date < today ? "ended" : "running";
}

/** Days from `today` to the goal's end day; negative once it has passed. */
export function daysLeft(endDate: string, today: string): number {
  return Math.round(
    (Date.parse(`${endDate}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / 86_400_000,
  );
}

/** How many tasks, routines and other items are linked (pages included in "other"). */
export function linkCounts(links: readonly GoalLink[]): {
  tasks: number;
  routines: number;
  other: number;
} {
  const tasks = links.filter((link) => link.item.kind === "task").length;
  const routines = links.filter((link) => link.item.kind === "routine").length;
  return { tasks, routines, other: links.length - tasks - routines };
}
