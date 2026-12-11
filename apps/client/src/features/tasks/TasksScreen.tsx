import { useApi } from "@secondbrain/api-client/react";
import { Button, FilterPill, Icon, Text, themes, useScheme } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useWindowDimensions, View } from "react-native";

import { useCreate } from "@/features/create";
import { Screen } from "@/features/shell";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { useTagFilter } from "@/lib/tag-filter";

import { boardSummary, filterBoard, QUICK_FILTERS, type QuickFilter, isLate } from "./boardModel";
import { KanbanBoard } from "./KanbanBoard";

/**
 * The user's tasks on their kanban board (design: Görevler), with quick filters worked out on
 * the client and the way to create one. G7 (T7.6.4): there is no list view; old `?view=list`
 * links land here too.
 */
export function TasksScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const create = useCreate();
  const wide = useWindowDimensions().width >= 768;
  const today = todayIn(deviceTimeZone());
  const [quick, setQuick] = useState<QuickFilter>("all");
  // The same query the board reads; the cache shares it.
  const board = useQuery({ queryKey: ["board"], queryFn: api.board.get });
  const { ids } = useTagFilter();
  const visible = board.data === undefined ? undefined : filterBoard(board.data, ids);
  const summary = visible === undefined ? null : boardSummary(visible, today);
  const header = (
    <View
      className="flex-row flex-wrap items-center"
      style={{ gap: 16, paddingTop: wide ? 32 : 16 }}
    >
      <View>
        {/* The page header is the screen's own (read once); this is the drawn title. */}
        <Text variant="page" aria-hidden accessibilityElementsHidden>
          {t("nav.tasks")}
        </Text>
        {summary === null ? null : (
          <Text variant="small" tone="muted">
            {summary.late === 0
              ? t("tasks.summary", { count: summary.total })
              : t("tasks.summaryLate", { count: summary.total, late: summary.late })}
          </Text>
        )}
      </View>
      <View style={{ marginLeft: "auto" }}>
        <Button
          title={t("tasks.new")}
          leading={<Icon icon="add" size={18} strokeWidth={2} color={c["on-primary"]} />}
          onPress={() => {
            create.open("task");
          }}
        />
      </View>
    </View>
  );
  const lateCount =
    visible === undefined
      ? 0
      : visible.columns.flatMap((column) => column.cards).filter((card) => isLate(card, today))
          .length;
  return (
    <Screen title={t("nav.tasks")} width="board" header={header}>
      <View
        className="flex-row flex-wrap"
        style={{ gap: 8 }}
        accessibilityRole="toolbar"
        accessibilityLabel={t("tasks.filters.label")}
      >
        {QUICK_FILTERS.map((filter) => (
          <FilterPill
            key={filter}
            label={t(`tasks.filters.${filter}`)}
            selected={quick === filter}
            {...(filter === "late" && lateCount > 0
              ? {
                  count: lateCount,
                  accessibilityLabel: `${t("tasks.filters.late")}, ${String(lateCount)}`,
                }
              : {})}
            onPress={() => {
              setQuick(filter);
            }}
          />
        ))}
      </View>
      <KanbanBoard quick={quick} today={today} />
      <View className="flex-row items-center" style={{ gap: 8 }}>
        <Icon icon="dragMove" size={16} color={c["ink-subtle"]} />
        <Text variant="meta" tone="subtle" className="flex-1">
          {t("tasks.boardHint")}
        </Text>
      </View>
    </Screen>
  );
}
