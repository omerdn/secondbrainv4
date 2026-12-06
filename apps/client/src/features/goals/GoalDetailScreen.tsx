import { ApiError } from "@secondbrain/api-client";
import { useApi } from "@secondbrain/api-client/react";
import { Card, EmptyState, Text, SplitLayout } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { Screen } from "@/features/shell";
import { formatDayAs, useDateFormat } from "@/lib/dates";
import { ItemLinksCard } from "@/lib/links";
import { ItemTagsCard } from "@/lib/tags";

import { GoalLinks } from "./GoalLinks";
import { GoalProgressCard } from "./GoalProgressCard";

/** A goal: its dates, progress (PRD D4, D6) and linked items (D1-D3). */
export function GoalDetailScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const format = useDateFormat();
  const api = useApi();
  const goal = useQuery({
    queryKey: ["goal", id],
    queryFn: () => api.goals.get(id),
  });

  if (goal.isPending) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  if (goal.isError) {
    const notFound = goal.error instanceof ApiError && goal.error.status === 404;
    return (
      <Screen title={t("nav.goals")}>
        {notFound ? (
          <EmptyState
            title={t("items.detail.notFound")}
            description={t("items.detail.notFoundHint")}
          />
        ) : (
          <EmptyState
            title={t("goals.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void goal.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }

  const { item, start_date, end_date } = goal.data;
  return (
    <Screen title={item.title} item={item.id}>
      <SplitLayout
        main={
          <>
            <GoalLinks goal={goal.data} />
          </>
        }
        aside={
          <>
            <Card className="gap-1">
              <Text tone="muted">
                {t("goals.dates", {
                  start: formatDayAs(start_date, format),
                  end: formatDayAs(end_date, format),
                })}
              </Text>
              {item.description !== null ? <Text>{item.description}</Text> : null}
            </Card>
            <GoalProgressCard goalId={id} />
            <ItemTagsCard itemId={id} readOnly={item.deleted_at !== null} />
            <ItemLinksCard itemId={id} kind="goal" readOnly={item.deleted_at !== null} />
          </>
        }
      />
    </Screen>
  );
}
