import type { TeamPlacementRequest, TeamVisibilityMode } from "@secondbrain/api-types";

export const VISIBILITY_MODES: readonly TeamVisibilityMode[] = ["all", "assignees"];

/** Where a new item goes: personal (`null`) or a team with its mode and people (PRD V12, TK4). */
export type Placement = TeamPlacementRequest | null;

/** The same placement in another team: mode kept, people dropped (they belong to the old team). */
export function inTeam(teamId: string | null, current: Placement): Placement {
  if (teamId === null) return null;
  return { team_id: teamId, visibility: current?.visibility ?? "all", assignees: [], watchers: [] };
}

/**
 * `userId` toggled in `role`. Someone is an assignee or a watcher, never both (T5.1.8), so
 * choosing one role takes them out of the other.
 */
export function toggledPerson(
  placement: TeamPlacementRequest,
  role: "assignees" | "watchers",
  userId: string,
): TeamPlacementRequest {
  const other = role === "assignees" ? "watchers" : "assignees";
  const list = placement[role] ?? [];
  const on = list.includes(userId);
  return {
    ...placement,
    [role]: on ? list.filter((id) => id !== userId) : [...list, userId],
    [other]: (placement[other] ?? []).filter((id) => id !== userId),
  };
}

/** The request's `team` field: absent for a personal item, empty lists left out. */
export function teamField(placement: Placement): { team?: TeamPlacementRequest } {
  if (placement === null) return {};
  const team: TeamPlacementRequest = { team_id: placement.team_id };
  if (placement.visibility !== undefined) team.visibility = placement.visibility;
  if ((placement.assignees ?? []).length > 0) team.assignees = placement.assignees;
  if ((placement.watchers ?? []).length > 0) team.watchers = placement.watchers;
  return { team };
}

/**
 * Whether going from `from` to `to` may let more people see a team item (V7): only "assignees" →
 * "all" widens.
 */
export function widens(from: TeamVisibilityMode | null, to: TeamVisibilityMode): boolean {
  return (from ?? "all") === "assignees" && to === "all";
}
