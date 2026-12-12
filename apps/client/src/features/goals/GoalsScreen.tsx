import { useApi } from "@secondbrain/api-client/react";
import { Button, EmptyState, Icon, StatePressable, Text, themes, useScheme } from "@secondbrain/ui";
import { useQueries, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useWindowDimensions, View } from "react-native";

import { useCreate } from "@/features/create";
import { Screen } from "@/features/shell";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { useOpenItem } from "@/lib/detail";
import { TagFilterEmpty, useTagFiltered } from "@/lib/tag-filter";

import { GoalCard } from "./GoalCard";
import { type GoalPhase, goalPhase } from "./model";

const PHASES: readonly GoalPhase[] = ["running", "completed", "ended"];

/** The user's goals as cards with both indicators, and how goals work (design: Hedefler, D1-D10). */
export function GoalsScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const openItem = useOpenItem();
  const create = useCreate();
  const wide = useWindowDimensions().width >= 768;
  const today = todayIn(deviceTimeZone());
  const [phase, setPhase] = useState<GoalPhase>("running");
  const goals = useQuery({
    queryKey: ["goals"],
    queryFn: () => api.items.filter({ kinds: ["goal"] }, { limit: 200 }),
  });
  const shown = useTagFiltered(goals.data?.items, (item) => item.id);
  // Each goal's dates decide its tab; the cards read the same cached goals.
  const details = useQueries({
    queries: shown.map((item) => ({
      queryKey: ["goal", item.id],
      queryFn: () => api.goals.get(item.id),
    })),
  });
  const phaseOf = new Map(
    details.flatMap((query) =>
      query.data === undefined ? [] : [[query.data.item.id, goalPhase(query.data, today)] as const],
    ),
  );
  // A goal whose dates are still loading stays on "running" so it does not blink between tabs.
  const inPhase = shown.filter((item) => (phaseOf.get(item.id) ?? "running") === phase);
  const count = (p: GoalPhase) =>
    shown.filter((item) => (phaseOf.get(item.id) ?? "running") === p).length;
  const startCreating = () => {
    create.open("goal");
  };

  const header = (
    <View
      className="flex-row flex-wrap items-center"
      style={{ gap: 16, paddingTop: wide ? 32 : 16 }}
    >
      <View className="shrink">
        <Text variant="page" aria-hidden accessibilityElementsHidden>
          {t("nav.goals")}
        </Text>
        <Text variant="small" tone="muted">
          {t("goals.page.subtitle")}
        </Text>
      </View>
      {goals.data === undefined || goals.data.items.length === 0 ? null : (
        <View style={{ marginLeft: "auto" }}>
          <Button
            title={t("goals.new")}
            leading={<Icon icon="add" size={18} strokeWidth={2} color={c["on-primary"]} />}
            onPress={startCreating}
          />
        </View>
      )}
    </View>
  );

  return (
    <Screen title={t("nav.goals")} width="wide" header={header}>
      {goals.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : goals.isError ? (
        <EmptyState
          title={t("goals.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void goals.refetch();
            },
          }}
        />
      ) : goals.data.items.length === 0 ? (
        <EmptyState
          title={t("goals.emptyTitle")}
          description={t("goals.emptyHint")}
          action={{ title: t("goals.new"), onPress: startCreating }}
        />
      ) : (
        <>
          <View
            role="tablist"
            className="flex-row"
            style={{ gap: 24, borderBottomWidth: 1, borderBottomColor: c.border }}
          >
            {PHASES.map((p) => {
              const selected = phase === p;
              return (
                <StatePressable
                  key={p}
                  role="tab"
                  accessibilityRole="tab"
                  accessibilityState={{ selected }}
                  aria-selected={selected}
                  accessibilityLabel={`${t(`goals.page.tabs.${p}`)}, ${String(count(p))}`}
                  onPress={() => {
                    setPhase(p);
                  }}
                  className="flex-row items-center"
                  style={{
                    height: 44,
                    gap: 6,
                    marginBottom: -1,
                    borderBottomWidth: 2,
                    borderBottomColor: selected ? c.primary : "transparent",
                  }}
                >
                  <Text weight={selected ? 700 : 600} tone={selected ? "default" : "muted"}>
                    {t(`goals.page.tabs.${p}`)}
                  </Text>
                  <Text weight={600} tone="muted" numeric>
                    {String(count(p))}
                  </Text>
                </StatePressable>
              );
            })}
          </View>
          <View className="flex-row flex-wrap items-start" style={{ gap: 24 }}>
            <View style={{ flexGrow: 2, flexShrink: 1, flexBasis: 520, minWidth: 0, gap: 16 }}>
              {shown.length === 0 ? (
                <TagFilterEmpty />
              ) : inPhase.length === 0 ? (
                <Text tone="muted" style={{ paddingVertical: 12 }}>
                  {t(`goals.page.none.${phase}`)}
                </Text>
              ) : (
                inPhase.map((item) => (
                  <GoalCard
                    key={item.id}
                    item={item}
                    today={today}
                    onOpen={() => {
                      openItem("goal", item.id);
                    }}
                  />
                ))
              )}
            </View>
            <HowGoalsWork />
          </View>
        </>
      )}
    </Screen>
  );
}

/** "Hedefler nasıl işler?": the three steps, in the app's rules (D1, D3, D4, D8). */
function HowGoalsWork() {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  return (
    <View
      style={{
        flexGrow: 1,
        flexShrink: 1,
        flexBasis: 300,
        minWidth: 0,
        gap: 18,
        padding: 24,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 16,
      }}
    >
      <Text variant="section">{t("goals.page.how.title")}</Text>
      {(["1", "2", "3"] as const).map((n) => (
        <View key={n} className="flex-row" style={{ gap: 12 }}>
          <View
            aria-hidden
            className="items-center justify-center"
            style={{
              width: 28,
              height: 28,
              borderRadius: 8,
              backgroundColor: c["type-hedef-soft"],
            }}
          >
            <Text weight={700} tone="inherit" style={{ color: c["type-hedef"] }}>
              {n}
            </Text>
          </View>
          <View className="flex-1">
            <Text weight={600}>{t(`goals.page.how.step${n}`)}</Text>
            <Text variant="small" tone="muted">
              {t(`goals.page.how.step${n}Hint`)}
            </Text>
          </View>
        </View>
      ))}
    </View>
  );
}
