import { ApiError } from "@secondbrain/api-client";
import { useApi } from "@secondbrain/api-client/react";
import { EmptyState } from "@secondbrain/ui";
import { type UseQueryResult, useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import { TagPicker } from "@/features/tags";
import { SaveAsTemplate } from "@/features/templates";
import { ItemDetail, type Loadable, roleLabels } from "@/lib/items";

import { MembersSection } from "./MembersSection";
import { VisibilitySection } from "./VisibilitySection";

function loadable<T, V>(query: UseQueryResult<T>, select: (data: T) => V): Loadable<V> {
  if (query.isSuccess) {
    return { status: "ready", value: select(query.data) };
  }
  if (query.isError) {
    return {
      status: "error",
      retry: () => {
        void query.refetch();
      },
    };
  }
  return { status: "loading" };
}

/** Detail of any item. An item the user cannot see looks the same as one that does not exist. */
export function ItemDetailScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const { state } = useSession();
  const [picking, setPicking] = useState(false);

  const item = useQuery({ queryKey: ["item", id], queryFn: () => api.items.get(id) });
  const enabled = item.isSuccess;
  const access = useQuery({
    queryKey: ["item", id, "access"],
    queryFn: () => api.access.explanation(id),
    enabled,
  });
  const tags = useQuery({
    queryKey: ["item", id, "tags"],
    queryFn: () => api.items.tags(id),
    enabled,
  });
  const links = useQuery({
    queryKey: ["item", id, "links"],
    queryFn: () => api.items.links(id),
    enabled,
  });

  if (item.isPending) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  if (item.isError) {
    const notFound = item.error instanceof ApiError && item.error.status === 404;
    return (
      <Screen title={t("items.detail.title")}>
        {notFound ? (
          <EmptyState
            title={t("items.detail.notFound")}
            description={t("items.detail.notFoundHint")}
          />
        ) : (
          <EmptyState
            title={t("items.detail.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void item.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }

  const ownedByMe =
    state.status === "signedIn" &&
    item.data.owner.type === "user" &&
    item.data.owner.user_id === state.user.id;
  return (
    <Screen title={item.data.title}>
      <ItemDetail
        item={item.data}
        ownedByMe={ownedByMe}
        roles={loadable(access, (data) => roleLabels(data.reasons))}
        explanation={loadable(access, (data) => data)}
        tags={loadable(tags, (data) => data)}
        links={loadable(links, (data) => data)}
        onOpenItem={(target) => {
          const href = `/items/${encodeURIComponent(target)}` as Href;
          router.push(href);
        }}
        onEditTags={
          item.data.deleted_at === null
            ? () => {
                setPicking(true);
              }
            : undefined
        }
      />
      <View className="pt-6">
        <SaveAsTemplate
          item={item.data}
          canEdit={access.data?.permissions.includes("edit") ?? false}
        />
      </View>
      <View className="pt-6">
        <VisibilitySection
          item={item.data}
          canManage={access.data?.permissions.includes("manage") ?? false}
        />
      </View>
      <View className="pt-6">
        <MembersSection item={item.data} me={state.status === "signedIn" ? state.user.id : null} />
      </View>
      <TagPicker
        itemId={id}
        visible={picking}
        onClose={() => {
          setPicking(false);
        }}
      />
    </Screen>
  );
}
