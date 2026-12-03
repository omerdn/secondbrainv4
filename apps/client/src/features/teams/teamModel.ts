import type {
  ActivityFilter,
  ActivityKind,
  ItemPermission,
  TeamPermission,
  TeamRole,
} from "@secondbrain/api-types";

/** The caller's teams; shared with tag colors and the filter bar. */
export const TEAMS_KEY = ["teams"] as const;

/** Colors offered for a new team (`#rrggbb`, lower case as the server stores them). */
export const TEAM_COLORS = ["#4f46e5", "#16a34a", "#0ea5e9", "#f97316", "#db2777", "#a855f7"];

export const ROLES: readonly TeamRole[] = ["admin", "manager", "member", "guest"];

export const ITEM_PERMISSIONS: readonly ItemPermission[] = [
  "view",
  "edit",
  "share",
  "link",
  "manage",
  "delete",
];

export const TEAM_PERMISSIONS: readonly TeamPermission[] = [
  "create_items",
  "assign",
  "invite_members",
  "manage_tags",
  "create_notebooks",
  "view_activity",
];

/** Admins and managers run the team and see its settings (PRD TK5). */
export function canManage(role: TeamRole): boolean {
  return role === "admin" || role === "manager";
}

/**
 * Whether `actor` may remove someone with `role` (TK7, T5.1.6): only admins remove admins and
 * managers. The server also checks the "invite members" right.
 */
export function mayRemove(actor: TeamRole, role: TeamRole): boolean {
  return actor === "admin" || (actor === "manager" && (role === "member" || role === "guest"));
}

/** `values` with `value` added or taken out, in the order of `all`. */
export function toggledIn<T>(all: readonly T[], values: readonly T[], value: T): T[] {
  const on = values.includes(value);
  return all.filter((entry) => (entry === value ? !on : values.includes(entry)));
}

export const ACTIVITY_KINDS: readonly ActivityKind[] = [
  "created",
  "completed",
  "assigned",
  "shared",
  "linked",
  "unlinked",
  "recorded",
];

/** Date ranges offered on the activity log (T5.2.3). */
export const ACTIVITY_LAST_DAYS = [1, 7, 30] as const;

/** What the activity log screen narrows by; empty lists and `null` mean "all". */
export interface ActivitySelection {
  people: string[];
  kinds: ActivityKind[];
  lastDays: number | null;
}

export const NO_ACTIVITY_SELECTION: ActivitySelection = { people: [], kinds: [], lastDays: null };

/**
 * The `GET /activity` filter for a team's log (A2, T5.2.7): always the team, then only what was
 * chosen. The server sees only narrowing rows, never an empty list.
 */
export function teamActivityFilter(
  teamId: string,
  selection: ActivitySelection,
  now: Date = new Date(),
): ActivityFilter {
  const filter: ActivityFilter = { team_ids: [teamId] };
  if (selection.people.length > 0) filter.people = selection.people;
  if (selection.kinds.length > 0) filter.kinds = selection.kinds;
  if (selection.lastDays !== null) {
    filter.since = new Date(now.getTime() - selection.lastDays * 86_400_000).toISOString();
  }
  return filter;
}
