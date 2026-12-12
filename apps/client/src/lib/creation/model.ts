import type {
  AccessPreview,
  AccessPreviewRequest,
  InvitationRole,
  Item,
  ItemFilter,
} from "@secondbrain/api-types";

/** What a new task or routine gets right after it is created (PRD UX11, B1, N2). */
export interface CreationExtras {
  /** Pages to link to the new item. */
  pages: PageRef[];
  /** Friends to invite. */
  friendIds: string[];
  role: InvitationRole;
  /** The goal to link the new item to (D12). */
  goal: GoalRef | null;
}

export interface GoalRef {
  id: string;
  title: string;
}

/** A page as the creation remembers it: enough to name it in the warning. */
export interface PageRef {
  id: string;
  title: string;
}

export const emptyExtras = (role: InvitationRole): CreationExtras => ({
  pages: [],
  friendIds: [],
  role,
  goal: null,
});

/**
 * Pages that can be linked from here: live ones the caller owns (only the owner links a page,
 * V4), matching the search.
 */
export function linkablePages(items: readonly Item[], me: string | null, query: string): Item[] {
  const needle = query.trim().toLocaleLowerCase("tr");
  return items.filter(
    (item) =>
      item.kind === "page" &&
      item.deleted_at === null &&
      item.owner.type === "user" &&
      item.owner.user_id === me &&
      (needle === "" || item.title.toLocaleLowerCase("tr").includes(needle)),
  );
}

/** Goals still open (D11) that a new item of `teamId`, or a personal one, may go to. */
export function goalFilter(teamId: string | null): ItemFilter {
  return {
    kinds: ["goal"],
    statuses: ["open"],
    ...(teamId === null ? {} : { team_ids: [teamId] }),
  };
}

/**
 * The goals to offer (D8, D12): the caller's own can always be linked to; for the others their
 * permissions decide. A personal item is not offered team goals.
 */
export function creationGoals(
  goals: readonly Item[],
  me: string | null,
  teamId: string | null,
): { own: Item[]; others: Item[] } {
  const fitting = goals.filter(
    (goal) => goal.kind === "goal" && (goal.owner.type === "team") === (teamId !== null),
  );
  const mine = (goal: Item) => goal.owner.type === "user" && goal.owner.user_id === me;
  return { own: fitting.filter(mine), others: fitting.filter((goal) => !mine(goal)) };
}

/** Linking the chosen pages to the new item (B1). */
export function linkRequests(itemId: string, extras: CreationExtras): AccessPreviewRequest[] {
  return extras.pages.map((page) => ({ action: "link", page_id: page.id, item_id: itemId }));
}

/** Inviting the chosen friends to the new item (N2). */
export function inviteRequests(itemId: string, extras: CreationExtras): AccessPreviewRequest[] {
  return extras.friendIds.map((userId) => ({
    action: "add_member",
    item_id: itemId,
    user_id: userId,
    role: extras.role,
  }));
}

/** Everything the extras would share, previewed together for one warning (V7). */
export function extrasRequests(itemId: string, extras: CreationExtras): AccessPreviewRequest[] {
  return [...linkRequests(itemId, extras), ...inviteRequests(itemId, extras)];
}

/**
 * The separate previews do not know that the invited people will also see the pages linked in
 * the same step (V7). This adds them to every such page, erring on the side of warning: someone
 * who can already see a page may be listed too.
 */
export function withInviteesOnPages(
  preview: AccessPreview,
  pages: readonly PageRef[],
  friendIds: readonly string[],
): AccessPreview {
  if (pages.length === 0 || friendIds.length === 0) return preview;
  const items = [...preview.items];
  for (const page of pages) {
    const at = items.findIndex((item) => item.item_id === page.id);
    const known = at === -1 ? [] : (items[at]?.new_viewers ?? []);
    const entry = {
      item_id: page.id,
      kind: "page",
      title: at === -1 ? page.title : (items[at]?.title ?? page.title),
      new_viewers: [...new Set([...known, ...friendIds])].sort(),
    };
    if (at === -1) items.push(entry);
    else items[at] = entry;
  }
  const people = [...preview.people];
  for (const id of friendIds) {
    if (!people.some((person) => person.id === id)) people.push({ id, display_name: null });
  }
  return { items, people };
}
