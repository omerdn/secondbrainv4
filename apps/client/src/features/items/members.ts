import type { Friend, Item, ItemMembers } from "@secondbrain/api-types";

export { rolesFor } from "@/lib/people";

/** Friends who are neither members nor invited yet: whom the owner can still invite. */
export function invitable(friends: readonly Friend[], members: ItemMembers): Friend[] {
  const taken = new Set([
    ...members.members.map((m) => m.user_id),
    ...members.pending.map((p) => p.user_id),
  ]);
  return friends.filter((friend) => !taken.has(friend.user_id));
}

/** Kinds an owner can hand over to a member (PRD N5); a page follows its notebook. */
export const TRANSFERABLE_KINDS: readonly string[] = [
  "task",
  "routine",
  "goal",
  "tracker",
  "notebook",
];

/**
 * Whether `me` can hand `item` over (N5): their own personal item of a transferable kind, not in
 * the trash. A team's items stay with the team.
 */
export function canTransfer(item: Item, me: string | null): boolean {
  return (
    me !== null &&
    item.owner.type === "user" &&
    item.owner.user_id === me &&
    item.deleted_at === null &&
    TRANSFERABLE_KINDS.includes(item.kind)
  );
}
