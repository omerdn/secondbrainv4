import { ApiError } from "@secondbrain/api-client";
import type { Item, ItemLink } from "@secondbrain/api-types";
import type { IconMeaning } from "@secondbrain/ui";

import { kindLabel } from "@/lib/items";

/** Kinds that link to a goal from their own detail (PRD B1, D8). */
export const GOAL_LINKING_KINDS: readonly string[] = ["task", "routine", "tracker"];

/** The icon that names an item's kind in a linked-objects list (UX12). */
export function kindIcon(kind: string): IconMeaning {
  return kindLabel(kind);
}

/**
 * Goals a task, routine or tracker can still be linked to: live, not yet linked, matching the
 * search. The list only holds goals the caller can see (V9).
 */
export function goalCandidates(
  goals: readonly Item[],
  links: readonly ItemLink[],
  query: string,
): Item[] {
  const linked = new Set(links.map((link) => link.item.id));
  const needle = query.trim().toLocaleLowerCase();
  return goals.filter(
    (goal) =>
      goal.kind === "goal" &&
      goal.deleted_at === null &&
      goal.archived_at === null &&
      !linked.has(goal.id) &&
      (needle === "" || goal.title.toLocaleLowerCase().includes(needle)),
  );
}

/** Whether a listed link can be removed from this detail: only its own link to a goal. */
export function removableHere(kind: string, link: ItemLink): boolean {
  return (
    GOAL_LINKING_KINDS.includes(kind) && link.direction === "outgoing" && link.item.kind === "goal"
  );
}

/** Why the server refuses a link to a goal (PRD D8), as the `item_id` field's code. */
export const GOAL_LINK_REFUSALS = ["not_goal_manager", "outside_goal", "members_differ"] as const;
export type GoalLinkRefusal = (typeof GOAL_LINK_REFUSALS)[number];

/** The D8 refusal an error carries, if it is one; shown next to the picked row (UX2). */
export function goalLinkRefusal(error: unknown): GoalLinkRefusal | undefined {
  if (!(error instanceof ApiError) || error.code !== "validation_failed") {
    return undefined;
  }
  const code = error.fields.item_id?.[0]?.code;
  return GOAL_LINK_REFUSALS.find((refusal) => refusal === code);
}
