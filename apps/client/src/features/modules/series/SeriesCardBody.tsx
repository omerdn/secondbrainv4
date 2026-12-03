import { useApi } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

/** A series' or film's furthest point inside its item card (M3). */
export function SeriesCardBody({ item }: { item: Item }) {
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
  const text =
    item.kind === "module:series-film"
      ? value >= 1
        ? t("series.watched")
        : t("series.notWatched")
      : t("series.episodeOf", { episode: value, total });
  return (
    <Text variant="label" tone="muted" className="font-normal">
      {text}
    </Text>
  );
}
