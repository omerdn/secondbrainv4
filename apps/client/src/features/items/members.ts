import type { Friend, ItemMembers } from "@secondbrain/api-types";

export { rolesFor } from "@/lib/people";

/** Friends who are neither members nor invited yet: whom the owner can still invite. */
export function invitable(friends: readonly Friend[], members: ItemMembers): Friend[] {
  const taken = new Set([
    ...members.members.map((m) => m.user_id),
    ...members.pending.map((p) => p.user_id),
  ]);
  return friends.filter((friend) => !taken.has(friend.user_id));
}
