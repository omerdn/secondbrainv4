import { useApi } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import { TagChip } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";

/** The caller's teams; the same cache as the teams screen, tag colors and the filter bar. */
export const TEAMS_LIST_KEY = ["teams"] as const;

/** The caller's team `teamId` from their team list, once it is loaded. */
export function useTeamSummary(teamId: string | null) {
  const api = useApi();
  const teams = useQuery({
    queryKey: TEAMS_LIST_KEY,
    queryFn: api.teams.list,
    enabled: teamId !== null,
  });
  return teamId === null ? undefined : teams.data?.find((team) => team.id === teamId);
}

/** The team an item belongs to, in its color (PRD TK4, T5.2.5); nothing for a personal item. */
export function TeamBadge({ item }: { item: Item }) {
  const teamId = item.owner.type === "team" ? item.owner.team_id : null;
  const team = useTeamSummary(teamId);
  if (team === undefined) return null;
  return <TagChip label={team.name} teamColor={team.color} />;
}
