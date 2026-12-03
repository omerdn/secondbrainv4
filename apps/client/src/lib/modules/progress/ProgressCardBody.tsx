import { useApi } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import type { ProgressNamespace } from "./ProgressScreen";

/** A progress item's furthest part inside its item card; `single` for a one-part kind (film). */
export function ProgressCardBody({
  item,
  ns,
  single,
}: {
  item: Item;
  ns: ProgressNamespace;
  single: boolean;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const summary = useQuery({
    queryKey: ["tracker", item.id, "summary"],
    queryFn: () => api.trackers.summary(item.id),
    enabled: item.deleted_at === null,
  });
  if (!summary.isSuccess) return null;
  const value = Number(summary.data.value ?? 0);
  const total = Number(summary.data.target_value);
  const text = single
    ? value >= 1
      ? t(`${ns}.singleDone`)
      : t(`${ns}.singleNotDone`)
    : t(`${ns}.partOf`, { part: value, total });
  return (
    <Text variant="label" tone="muted" className="font-normal">
      {text}
    </Text>
  );
}
