import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item, RoutineDay, TrackerAmount } from "@secondbrain/api-types";
import {
  Button,
  Icon,
  IconButton,
  StatePressable,
  Text,
  themes,
  useEntrance,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AccessibilityInfo, Animated, View } from "react-native";

import { useDoneToast } from "@/lib/complete-task";
import { navItem } from "@/lib/shortcuts";
import { addDays, todayIn } from "@/lib/dates";
import { StatusLineText, useStatusLine } from "@/lib/items";

import { currentPlan, finishedTheDay, isLive, MAX_SEGMENTS, STRIP_DAYS } from "./card";
import { describePlan } from "./describe";
import { useTrackerAmounts } from "./TrackerAmounts";
import { WeekStrip } from "./WeekStrip";

/**
 * A routine on the Routines page (design: Rutinler, PRD R4, R7, R10): its plan, today's repeats
 * with a one-tap +1, a small celebration when the last repeat lands, the last seven days (R15) and
 * the current streak.
 * The header opens the routine; the +1 sits outside that link.
 */
export function RoutineCard({ item, onOpen }: { item: Item; onOpen: () => void }) {
  const id = item.id;
  const line = useStatusLine(id);
  const { t, i18n } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const c = themes[useScheme()];
  const routine = useQuery({ queryKey: ["routine", id], queryFn: () => api.routines.get(id) });
  const today = routine.data === undefined ? null : todayIn(routine.data.timezone);
  const from = today === null ? null : addDays(today, 1 - STRIP_DAYS);
  const days = useQuery({
    queryKey: ["routine", id, "days", from, today],
    queryFn: () => api.routines.days(id, { from: from ?? "", to: today ?? "" }),
    enabled: today !== null,
  });
  const streak = useQuery({
    queryKey: ["routine", id, "streak"],
    queryFn: () => api.routines.streak(id),
  });
  const [celebrating, setCelebrating] = useState(false);
  const pop = useEntrance(celebrating, 240);
  const day = days.data?.find((d) => d.date === today);
  // The mutation keeps the callbacks it started with; the day it compares against is read live.
  const dayRef = useRef(day);
  dayRef.current = day;
  const refresh = (next: RoutineDay) => {
    const before = dayRef.current;
    if (before !== undefined && finishedTheDay(before, next)) {
      setCelebrating(true);
      AccessibilityInfo.announceForAccessibility(t("routines.card.celebrate"));
    }
    if (!next.complete) setCelebrating(false);
    void client.invalidateQueries({ queryKey: ["routine", id] });
    void client.invalidateQueries({ queryKey: ["today"] });
  };
  const doneToast = useDoneToast();
  const add = useIdempotentMutation<RoutineDay, { date: string; entries?: TrackerAmount[] }>(
    ({ date, entries }, idempotencyKey) =>
      api.routines.complete(id, { date, entries }, { idempotencyKey }),
    {
      onSuccess: (next, { date }) => {
        doneToast(t("routines.marked", { title: item.title }), () => {
          undo.mutate({ date });
        });
        refresh(next);
      },
    },
  );
  const amounts = useTrackerAmounts(id, (date, entries) => {
    add.mutate({ date, entries });
  });
  const undo = useIdempotentMutation<RoutineDay, { date: string }>(
    ({ date }, idempotencyKey) => api.routines.undo(id, date, { idempotencyKey }),
    { onSuccess: refresh },
  );

  const title = item.title;
  const plan =
    routine.data === undefined || today === null ? null : currentPlan(routine.data.versions, today);
  const planText =
    plan === undefined || plan === null
      ? ""
      : plan.daily_target > 1
        ? `${describePlan(plan.rrule, t, i18n.language)} · ${t("routines.card.perDay", { count: plan.daily_target })}`
        : describePlan(plan.rrule, t, i18n.language);
  const live = routine.data !== undefined && isLive(routine.data);
  const busy = add.isPending || undo.isPending;
  const segments = day !== undefined && day.target <= MAX_SEGMENTS ? day.target : 0;

  return (
    <View
      testID={`routine-card-${id}`}
      style={{
        flexGrow: 1,
        flexShrink: 1,
        flexBasis: 420,
        minWidth: 0,
        gap: 18,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 16,
        paddingTop: 20,
        paddingHorizontal: 20,
        paddingBottom: 16,
      }}
    >
      {amounts.sheet}
      <StatePressable
        {...navItem("routine", item.id)}
        accessibilityRole="link"
        accessibilityLabel={title}
        onPress={onOpen}
        className="flex-row items-start"
        style={({ hovered }) => ({
          gap: 14,
          borderRadius: 12,
          opacity: hovered ? 0.85 : 1,
          ...webTransition(),
        })}
      >
        <View
          aria-hidden
          className="items-center justify-center"
          style={{ width: 44, height: 44, borderRadius: 12, backgroundColor: c["type-rutin-soft"] }}
        >
          <Icon icon="routine" size={20} color={c["type-rutin"]} />
        </View>
        <View className="flex-1">
          <Text weight={700} style={{ fontSize: 17, lineHeight: 23 }} numberOfLines={2}>
            {title}
          </Text>
          {planText === "" ? null : (
            <Text variant="small" tone="muted">
              {planText}
            </Text>
          )}
          {line === null ? null : <StatusLineText line={line} today={today ?? undefined} />}
        </View>
      </StatePressable>
      <View
        className="flex-row items-center"
        style={{
          gap: 16,
          backgroundColor: c.bg,
          borderRadius: 12,
          paddingVertical: 10,
          paddingLeft: 16,
          paddingRight: 10,
          minHeight: 64,
        }}
      >
        <View className="flex-1" style={{ gap: 6 }}>
          {day === undefined ? (
            <Text variant="meta" tone="muted">
              {days.isError ? t("routines.markFailed") : t("common.loading")}
            </Text>
          ) : !day.scheduled ? (
            <Text variant="meta" weight={600} tone="muted">
              {t("routines.card.off")}
            </Text>
          ) : (
            <>
              <Text variant="meta" weight={600} tone="strong" numeric>
                {t("routines.card.today", { done: day.done, target: day.target })}
              </Text>
              {segments === 0 ? null : (
                <View
                  role="img"
                  aria-label={t("today.routineDots", { done: day.done, target: day.target })}
                  accessibilityLabel={t("today.routineDots", {
                    done: day.done,
                    target: day.target,
                  })}
                  className="flex-row"
                  style={{ gap: 4 }}
                >
                  {Array.from({ length: segments }, (_, i) => (
                    <View
                      key={i}
                      style={{
                        flex: 1,
                        height: 6,
                        borderRadius: 999,
                        backgroundColor: i < day.done ? c.primary : c.border,
                      }}
                    />
                  ))}
                </View>
              )}
            </>
          )}
        </View>
        {day !== undefined && day.scheduled && live && day.done > 0 ? (
          <IconButton
            icon="undo"
            label={t("routines.undo")}
            accessibilityLabel={t("today.undoOf", { title })}
            disabled={busy}
            onPress={() => {
              undo.mutate({ date: day.date });
            }}
          />
        ) : null}
        {day !== undefined && day.scheduled && live ? (
          <Button
            title={t("routines.plusOne")}
            accessibilityLabel={t("today.markOf", { title })}
            variant={day.complete ? "secondary" : "soft"}
            disabled={busy}
            onPress={() => {
              amounts.start(day.date);
            }}
          />
        ) : null}
      </View>
      {celebrating ? (
        <Animated.View
          accessibilityLiveRegion="polite"
          style={{
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
            opacity: pop,
            transform: [{ scale: pop.interpolate({ inputRange: [0, 1], outputRange: [0.9, 1] }) }],
          }}
        >
          <View
            className="items-center justify-center"
            style={{ width: 24, height: 24, borderRadius: 12, backgroundColor: c.primary }}
          >
            <Icon icon="confirm" size={14} strokeWidth={2.4} color={c["on-primary"]} />
          </View>
          <Text weight={600} tone="primary">
            {t("routines.card.celebrate")}
          </Text>
        </Animated.View>
      ) : null}
      {add.isError || undo.isError ? (
        <Text variant="meta" tone="danger" accessibilityRole="alert">
          {t("routines.markFailed")}
        </Text>
      ) : null}
      {today === null || days.data === undefined ? null : (
        <WeekStrip today={today} days={days.data} />
      )}
      <View
        className="flex-row"
        style={{ gap: 20, borderTopWidth: 1, borderTopColor: c.divider, paddingTop: 12 }}
      >
        <Text variant="meta" tone="muted" numeric>
          {streak.data === undefined
            ? t("routines.streakLabel")
            : t("routines.streak", { count: streak.data.current })}
        </Text>
        {streak.data?.today_pending === true ? (
          <Text variant="meta" tone="subtle">
            {t("routines.streakPending")}
          </Text>
        ) : null}
      </View>
    </View>
  );
}
