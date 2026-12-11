import { useApi } from "@secondbrain/api-client/react";
import {
  Button,
  EmptyState,
  Icon,
  StatePressable,
  Text,
  themes,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useWindowDimensions, View } from "react-native";

import { useCreate } from "@/features/create";
import { Screen } from "@/features/shell";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { useOpenItem } from "@/lib/detail";
import { TagFilterEmpty, useTagFiltered } from "@/lib/tag-filter";

import { todayState } from "./card";
import { RoutineCard } from "./RoutineCard";

/** The user's routines as cards with today's +1 and the streak (design: Rutinler, PRD R1-R14). */
export function RoutinesScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const openItem = useOpenItem();
  const create = useCreate();
  const wide = useWindowDimensions().width >= 768;
  const today = todayIn(deviceTimeZone());
  const routines = useQuery({
    queryKey: ["routines"],
    queryFn: () => api.items.filter({ kinds: ["routine"] }, { limit: 200 }),
  });
  // Today's planned routines, from the same query the Today screen reads.
  const day = useQuery({ queryKey: ["today", today], queryFn: () => api.today.get(today) });
  const shown = useTagFiltered(routines.data?.items, (item) => item.id);
  const startCreating = () => {
    create.open("routine");
  };
  const count = routines.data?.items.length ?? 0;
  const state = day.data === undefined ? null : todayState(day.data.routines);
  const subtitle =
    routines.data === undefined
      ? null
      : state === null
        ? t("routines.page.count", { count })
        : `${t("routines.page.count", { count })} · ${t(`routines.page.today.${state.state}`, {
            done: state.done,
            total: state.total,
          })}`;

  const header = (
    <View
      className="flex-row flex-wrap items-center"
      style={{ gap: 16, paddingTop: wide ? 32 : 16 }}
    >
      <View>
        <Text variant="page" aria-hidden accessibilityElementsHidden>
          {t("nav.routines")}
        </Text>
        {subtitle === null ? null : (
          <Text variant="small" tone="muted">
            {subtitle}
          </Text>
        )}
      </View>
      {count === 0 ? null : (
        <View style={{ marginLeft: "auto" }}>
          <Button
            title={t("routines.new")}
            leading={<Icon icon="add" size={18} strokeWidth={2} color={c["on-primary"]} />}
            onPress={startCreating}
          />
        </View>
      )}
    </View>
  );

  return (
    <Screen title={t("nav.routines")} width="wide" header={header}>
      {routines.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : routines.isError ? (
        <EmptyState
          title={t("routines.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void routines.refetch();
            },
          }}
        />
      ) : routines.data.items.length === 0 ? (
        <EmptyState
          title={t("routines.emptyTitle")}
          description={t("routines.emptyHint")}
          action={{ title: t("routines.new"), onPress: startCreating }}
        />
      ) : shown.length === 0 ? (
        <TagFilterEmpty />
      ) : (
        <View className="flex-row flex-wrap" style={{ gap: 20, marginTop: 4 }}>
          {shown.map((item) => (
            <RoutineCard
              key={item.id}
              item={item}
              onOpen={() => {
                openItem("routine", item.id);
              }}
            />
          ))}
          <StatePressable
            accessibilityRole="button"
            accessibilityLabel={t("routines.page.newCard")}
            onPress={startCreating}
            className="items-center justify-center"
            style={({ hovered, pressed }) => ({
              flexGrow: 1,
              flexShrink: 1,
              flexBasis: 420,
              minWidth: 0,
              minHeight: 140,
              gap: 6,
              padding: 20,
              borderRadius: 16,
              borderWidth: 1.5,
              borderStyle: "dashed",
              borderColor: hovered ? c["ink-subtle"] : c["border-strong"],
              backgroundColor: pressed ? c["surface-2"] : "transparent",
              ...webTransition(),
            })}
          >
            <View
              aria-hidden
              className="items-center justify-center"
              style={{
                width: 44,
                height: 44,
                borderRadius: 12,
                backgroundColor: c["primary-soft"],
              }}
            >
              <Icon icon="add" size={20} strokeWidth={2} color={c.primary} />
            </View>
            <Text weight={700} style={{ fontSize: 15 }}>
              {t("routines.new")}
            </Text>
            <Text variant="small" tone="muted" style={{ textAlign: "center" }}>
              {t("routines.page.newHint")}
            </Text>
          </StatePressable>
        </View>
      )}
    </Screen>
  );
}
