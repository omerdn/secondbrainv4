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
