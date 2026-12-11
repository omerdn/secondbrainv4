import { useApi } from "@secondbrain/api-client/react";
import { Icon, StatePressable, Text, themes, useScheme, webTransition } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { deviceTimeZone, todayIn } from "@/lib/dates";

import { barShare, lastWeek, rangeOf } from "./model";
import { useDuration } from "./SessionWidgets";

const BAR_HEIGHT = 40;

/**
 * Work time from sessions over the last seven days (design: Takipler, "Kendiliğinden
 * tutulanlar"; PRD W5). It is only counted, never entered by hand; the card opens the statistics.
 */
export function WorkTimeCard() {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const c = themes[useScheme()];
  const duration = useDuration();
  const today = todayIn(deviceTimeZone());
  const { from, to } = rangeOf(today, 7);
  const stats = useQuery({
    queryKey: ["sessions", "stats", from, to],
    queryFn: () => api.sessions.stats({ from, to }),
  });
  const week = lastWeek(today, stats.data?.days ?? []);
  const busiest = Math.max(0, ...week.map((day) => day.work_ms));
  const weekdays = t("trackers.page.weekdaysShort", { returnObjects: true }) as readonly string[];
  const dayName = (date: string) => weekdays[new Date(`${date}T00:00:00Z`).getUTCDay()] ?? "";
  const total = stats.data?.work_ms ?? 0;
  const open = () => {
    const href = "/session/stats" as Href;
    router.push(href);
  };
  return (
    <StatePressable
      accessibilityRole="link"
      accessibilityLabel={`${t("trackers.page.workTime")}: ${duration(total)}, ${t("trackers.page.workTimeHint")}`}
      onPress={open}
      className="flex-row flex-wrap items-center"
      style={({ hovered }) => ({
        columnGap: 24,
        rowGap: 12,
        paddingVertical: 20,
        paddingHorizontal: 24,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: hovered ? c["border-strong"] : c.border,
        borderRadius: 16,
        ...webTransition(),
      })}
    >
      <View
        className="flex-row items-center"
        style={{ gap: 14, flexGrow: 1, flexShrink: 1, flexBasis: 260 }}
      >
        <View
          aria-hidden
          className="items-center justify-center"
          style={{ width: 44, height: 44, borderRadius: 12, backgroundColor: c["primary-soft"] }}
        >
          <Icon icon="session" size={20} color={c.primary} />
        </View>
        <View className="shrink">
          <Text weight={700} style={{ fontSize: 16 }}>
            {t("trackers.page.workTime")}
          </Text>
          <Text variant="small" tone="muted">
            {t("trackers.page.workTimeHint")}
          </Text>
        </View>
      </View>
      <Text variant="section" weight={700} numeric style={{ fontSize: 28, lineHeight: 34 }}>
        {stats.isPending ? "…" : duration(total)}
      </Text>
      <View
        role="img"
        aria-label={week.map((day) => `${dayName(day.date)}: ${duration(day.work_ms)}`).join(", ")}
        className="flex-row items-end"
        style={{ gap: 8, height: 64 }}
      >
        {week.map((day) => {
          const share = barShare(day.work_ms, busiest);
          const isToday = day.date === today;
          return (
            <View key={day.date} className="items-center" style={{ gap: 4 }}>
              <View
                style={{
                  width: 22,
                  height: share > 0 ? Math.max(6, share * BAR_HEIGHT) : 4,
                  borderRadius: 6,
                  backgroundColor: share > 0 ? c.primary : c.border,
                }}
              />
              <Text
                variant="meta"
                weight={isToday ? 700 : 400}
                tone={isToday ? "default" : "muted"}
              >
                {dayName(day.date)}
              </Text>
            </View>
          );
        })}
      </View>
      <Text weight={600} tone="inherit" style={{ color: c["primary-ink"] }}>
        {t("trackers.page.details")}
      </Text>
    </StatePressable>
  );
}
