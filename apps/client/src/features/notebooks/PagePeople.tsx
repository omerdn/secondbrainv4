import { useApi } from "@secondbrain/api-client/react";
import { Avatar } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import type { Presence } from "@/lib/editor/collab";

export interface PagePerson {
  id: string;
  name: string;
  /** Has the page open right now (Y3). */
  here: boolean;
}

/**
 * The people of a page for its top bar (Y9): the notebook's and the page's own members, then anyone else who has the
 * page open (through a link, V2). Members with the page open are marked, and the viewer's own
 * other windows count as the viewer being here.
 */
export function pagePeople(
  members: readonly { user_id: string; display_name: string }[],
  present: readonly Presence[],
  me: string | null,
): PagePerson[] {
  const here = new Set(present.map((person) => person.id));
  const known = new Set<string>();
  const listed: PagePerson[] = [];
  // Someone can be in the notebook and on the page itself (Y7): listed once.
  for (const member of members) {
    if (known.has(member.user_id)) continue;
    known.add(member.user_id);
    listed.push({
      id: member.user_id,
      name: member.display_name,
      here: member.user_id === me || here.has(member.user_id),
    });
  }
  const visitors = present
    .filter((person) => !known.has(person.id) && !person.self)
    .map((person) => ({ id: person.id, name: person.name, here: true }));
  return [...listed, ...visitors];
}

/** Avatars of a page's people, a green dot on those who have it open (Y3, Y9). */
export function PagePeople({
  notebookId,
  pageId,
  present,
  me,
}: {
  notebookId: string;
  /** The page's own members (Y7) are people of the page, too. */
  pageId: string;
  present: readonly Presence[];
  me: string | null;
}) {
  const { t } = useTranslation();
  const api = useApi();
  // Someone who sees the page only through a link cannot see the notebook's members (V9).
  const members = useQuery({
    queryKey: ["item", notebookId, "members"],
    queryFn: () => api.items.members(notebookId),
    retry: false,
  });
  const own = useQuery({
    queryKey: ["item", pageId, "members"],
    queryFn: () => api.items.members(pageId),
    retry: false,
  });
  const people = pagePeople(
    [...(members.data?.members ?? []), ...(own.data?.members ?? [])],
    present,
    me,
  );
  if (people.length === 0) return null;
  return (
    <View className="flex-row flex-wrap items-center gap-1">
      {people.map((person) => {
        const name = person.id === me ? t("notebooks.bar.you", { name: person.name }) : person.name;
        return (
          <View
            key={person.id}
            accessible
            accessibilityLabel={person.here ? t("notebooks.bar.here", { name }) : name}
          >
            <Avatar name={person.name} size="sm" />
            {person.here ? (
              <View
                testID={`present-${person.id}`}
                className="absolute rounded-full border border-background bg-success"
                style={{ width: 10, height: 10, right: -2, bottom: -2 }}
              />
            ) : null}
          </View>
        );
      })}
    </View>
  );
}
