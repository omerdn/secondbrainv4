import { useApi } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

/** Today's calories inside the limit's item card (K2). */
export function CaloriesCardBody({ item }: { item: Item }) {
  const { t } = useTranslation();
  const api = useApi();
  const today = useQuery({
    queryKey: ["tracker", item.id, "summary"],
    queryFn: () => api.trackers.summary(item.id),
    enabled: item.deleted_at === null,
  });
  if (!today.isSuccess) return null;
  return (
    <Text variant="label" tone={today.data.over_limit ? "danger" : "muted"} className="font-normal">
      {t("calories.todayOf", { value: today.data.value ?? "0", limit: today.data.target_value })}
    </Text>
  );
}
