import { useApi } from "@secondbrain/api-client/react";
import { cx, Input, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { FriendChecklist, rolesFor } from "@/lib/people";

import { type CreationExtras, linkablePages, type PageRef } from "./model";

/** Optional pages to link to the new item (PRD B1); only the caller's own pages are offered. */
export function PagesField({
  me,
  value,
  onChange,
}: {
  me: string | null;
  value: readonly PageRef[];
  onChange: (pages: PageRef[]) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [query, setQuery] = useState("");
  const pages = useQuery({
    queryKey: ["items", "filter", "creation-pages"],
    queryFn: () => api.items.filter({ kinds: ["page"] }, { limit: 200 }),
  });
  const own = pages.isSuccess ? linkablePages(pages.data.items, me, "") : [];
  const shown = pages.isSuccess ? linkablePages(pages.data.items, me, query) : [];
  return (
    <View className="gap-2">
      <Text tone="muted">{t("creation.pagesHint")}</Text>
      {pages.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : pages.isError ? (
        <Text tone="danger">{t("creation.pagesFailed")}</Text>
      ) : own.length === 0 ? (
        <Text tone="muted">{t("creation.noPages")}</Text>
      ) : (
        <>
          <Input label={t("creation.searchPages")} value={query} onChangeText={setQuery} />
          {shown.map((page) => {
            const checked = value.some((chosen) => chosen.id === page.id);
            return (
              <Pressable
                key={page.id}
                accessibilityRole="checkbox"
                accessibilityLabel={page.title}
                aria-checked={checked}
                onPress={() => {
                  onChange(
                    checked
                      ? value.filter((chosen) => chosen.id !== page.id)
                      : [...value, { id: page.id, title: page.title }],
                  );
                }}
                className="min-h-10 flex-row items-center gap-2 rounded-md px-1 py-1.5 active:opacity-70"
              >
                <View
                  className={cx(
                    "h-5 w-5 items-center justify-center rounded-sm border",
                    checked ? "border-primary bg-primary" : "border-border",
                  )}
                >
                  {checked ? <Text variant="meta">✓</Text> : null}
                </View>
                <Text className="flex-1" numberOfLines={1}>
                  {page.title}
                </Text>
              </Pressable>
            );
          })}
        </>
      )}
    </View>
  );
}

/** Friends to invite to the new item, with their role (PRD N2, UX13). */
export function MembersField({
  kind,
  value,
  onChange,
}: {
  kind: string;
  value: CreationExtras;
  onChange: (changes: Partial<CreationExtras>) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const friends = useQuery({ queryKey: ["friends", "list"], queryFn: () => api.friends.list() });
  return (
    <View className="gap-2">
      <Text variant="small" weight={600}>
        {t("members.title")}
      </Text>
      {friends.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : (friends.data ?? []).length === 0 ? (
        <Text tone="muted">{t("creation.noFriends")}</Text>
      ) : (
        <>
          <View className="flex-row flex-wrap gap-2">
            {rolesFor(kind).map((role) => (
              <Pressable
                key={role}
                accessibilityRole="radio"
                accessibilityState={{ selected: value.role === role }}
                accessibilityLabel={t(`items.roles.${role}`)}
                onPress={() => {
                  onChange({ role });
                }}
                className={cx(
                  "rounded-full border px-3 py-1.5",
                  value.role === role ? "border-primary bg-primary/10" : "border-border",
                )}
              >
                <Text>{t(`items.roles.${role}`)}</Text>
              </Pressable>
            ))}
          </View>
          <FriendChecklist
            friends={friends.data ?? []}
            selected={value.friendIds}
            onChange={(friendIds) => {
              onChange({ friendIds });
            }}
          />
        </>
      )}
    </View>
  );
}
