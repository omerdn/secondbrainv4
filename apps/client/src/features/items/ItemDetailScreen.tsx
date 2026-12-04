import { ApiError } from "@secondbrain/api-client";
import { useApi } from "@secondbrain/api-client/react";
import { EmptyState } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";

import { ItemSettings } from "./ItemActions";

/** Detail of any item. An item the user cannot see looks the same as one that does not exist. */
export function ItemDetailScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const { state } = useSession();

  const item = useQuery({ queryKey: ["item", id], queryFn: () => api.items.get(id) });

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

  // The item's body is its info, tags and links; members and visibility sit behind the person icon.
  return (
    <Screen title={item.data.title} item={item.data.id}>
      <ItemSettings id={id} me={state.status === "signedIn" ? state.user.id : null} />
    </Screen>
  );
}
