import type { Tag } from "@secondbrain/api-types";
import { useApi } from "@secondbrain/api-client/react";
import { useQuery } from "@tanstack/react-query";
import type { TFunction } from "i18next";

/**
 * The color to draw each tag in: a team tag takes its team's color, a personal tag none (PRD E3,
 * T5.1.4). Tags carry only `team_id`; the colors come from the caller's team list, which is
 * fetched only when one of `tags` belongs to a team.
 */
export function useTagColors(tags: readonly Tag[] | undefined): (tag: Tag) => string | null {
  const api = useApi();
  const hasTeamTags = tags?.some((tag) => tag.team_id !== null) ?? false;
  const teams = useQuery({ queryKey: ["teams"], queryFn: api.teams.list, enabled: hasTeamTags });
  const colors = new Map(teams.data?.map((team) => [team.id, team.color]));
  return (tag) => (tag.team_id === null ? null : (colors.get(tag.team_id) ?? null));
}

/** Colors offered for a personal tag; the server accepts any `#rrggbb` (E4). */
export const TAG_COLORS = [
  "#ef4444",
  "#f97316",
  "#eab308",
  "#22c55e",
  "#06b6d4",
  "#3b82f6",
  "#8b5cf6",
  "#ec4899",
] as const;

/** Catalog keys of the offered tag and team colors (`tags.colorNames`). */
const NAMES = {
  "#ef4444": "red",
  "#f97316": "orange",
  "#eab308": "yellow",
  "#22c55e": "green",
  "#06b6d4": "cyan",
  "#3b82f6": "blue",
  "#8b5cf6": "violet",
  "#ec4899": "pink",
  "#4f46e5": "indigo",
  "#16a34a": "green",
  "#0ea5e9": "sky",
  "#db2777": "pink",
  "#a855f7": "violet",
} as const;

/** The color in words; one outside the offered sets keeps its code. */
export function colorName(color: string, t: TFunction): string {
  return color in NAMES
    ? t(`tags.colorNames.${NAMES[color as keyof typeof NAMES]}`)
    : t("tags.colorOption", { color });
}

/** The dot color of a personal tag; team tags take their team's style instead (E3). */
export function personalColor(tag: Tag): string | null {
  return tag.team_id === null ? tag.color : null;
}
