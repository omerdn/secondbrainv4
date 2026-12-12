import { ApiError } from "@secondbrain/api-client";
import { useApi } from "@secondbrain/api-client/react";
import { Card, EmptyState, IconButton, Text, SplitLayout } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { Screen } from "@/features/shell";
import { formatDayAs, useDateFormat } from "@/lib/dates";
import { ItemLinksCard } from "@/lib/links";
import { ItemTagsCard } from "@/lib/tags";

import { GoalCompletion } from "./GoalCompletion";
import { GoalDatesSheet } from "./GoalDatesSheet";
import { GoalLinks } from "./GoalLinks";
import { GoalProgressCard } from "./GoalProgressCard";

/** A goal: its dates, which can be moved (PRD D7), progress (D4, D6) and linked items (D1-D3). */
export function GoalDetailScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const format = useDateFormat();
  const api = useApi();
  const [editingDates, setEditingDates] = useState(false);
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
  const editable = item.deleted_at === null && item.archived_at === null;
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
              <View className="flex-row items-center justify-between gap-2">
                <Text tone="muted" className="flex-1">
                  {t("goals.dates", {
                    start: formatDayAs(start_date, format),
                    end: formatDayAs(end_date, format),
                  })}
                </Text>
                {editable ? (
                  <IconButton
                    icon="rename"
                    label={t("goals.editDates")}
                    onPress={() => {
                      setEditingDates(true);
                    }}
                  />
                ) : null}
              </View>
              {item.description !== null ? <Text>{item.description}</Text> : null}
              <GoalCompletion goal={goal.data} />
            </Card>
            <GoalProgressCard goalId={id} />
            <ItemTagsCard itemId={id} readOnly={item.deleted_at !== null} />
            <ItemLinksCard itemId={id} kind="goal" readOnly={item.deleted_at !== null} />
          </>
        }
      />
      <GoalDatesSheet
        goal={goal.data}
        visible={editingDates}
        onClose={() => {
          setEditingDates(false);
        }}
      />
    </Screen>
  );
}
