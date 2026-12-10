import type { AccessPreview, InvitationRole } from "@secondbrain/api-types";

/** The roles an invitation may offer on an item of `kind` (mirrors the server's `role_allowed`). */
export function rolesFor(kind: string): InvitationRole[] {
  // Notebooks and pages have editors and viewers (Y7).
  return kind === "notebook" || kind === "page" ? ["editor", "viewer"] : ["assignee", "watcher"];
}

/** A friend as the picker shows them. */
export interface Pickable {
  user_id: string;
  display_name: string;
}

/** Friends whose name contains the search, ignoring case and surrounding spaces (UX13). */
export function searchFriends<T extends Pickable>(friends: readonly T[], query: string): T[] {
  const needle = query.trim().toLocaleLowerCase("tr");
  if (needle === "") return [...friends];
  return friends.filter((friend) => friend.display_name.toLocaleLowerCase("tr").includes(needle));
}

/** `selected` with `id` added, or removed if it was there. */
export function toggled(selected: readonly string[], id: string): string[] {
  return selected.includes(id) ? selected.filter((s) => s !== id) : [...selected, id];
}

/**
 * One warning for several actions (UX13, V7): every object whose viewers would grow, once, with
 * everyone who would gain access to it; and everyone, once. Adding several people at once is the
 * same as adding them one by one, so the answers only need to be joined.
 */
export function mergePreviews(previews: readonly AccessPreview[]): AccessPreview {
  const items = new Map<string, AccessPreview["items"][number]>();
  const people = new Map<string, AccessPreview["people"][number]>();
  for (const preview of previews) {
    for (const item of preview.items) {
      const known = items.get(item.item_id);
      items.set(
        item.item_id,
        known === undefined
          ? { ...item, new_viewers: [...item.new_viewers] }
          : {
              ...known,
              new_viewers: [...new Set([...known.new_viewers, ...item.new_viewers])].sort(),
            },
      );
    }
    for (const person of preview.people) {
      const known = people.get(person.id);
      if (known === undefined || known.display_name === null) people.set(person.id, person);
    }
  }
  const losing = previews.flatMap((preview) => preview.losing ?? []);
  const losingPeople = new Map(
    previews.flatMap((preview) => preview.losing_people ?? []).map((p) => [p.id, p]),
  );
  const notSeeing = new Map(
    previews.flatMap((preview) => preview.not_seeing ?? []).map((p) => [p.id, p]),
  );
  return {
    items: [...items.values()],
    people: [...people.values()],
    ...(losing.length > 0 ? { losing, losing_people: [...losingPeople.values()] } : {}),
    ...(notSeeing.size > 0 ? { not_seeing: [...notSeeing.values()] } : {}),
  };
}
