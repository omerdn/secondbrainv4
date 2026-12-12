import type { RoutineDay } from "@secondbrain/api-types";
import { Icon, Text, themes, useScheme } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { addDays } from "@/lib/dates";

import { STRIP_DAYS, stripState } from "./card";

const HEIGHT = 28;

/**
 * The last seven days ending today, in the routine's time zone (PRD R15, design: Rutinler). Each
 * state has its own shape, not only its color: a check, a part-filled box, an empty box, or a
 * dash for a day without a repeat. It only shows; marking past days stays on the detail (R7).
 */
export function WeekStrip({ today, days }: { today: string; days: readonly RoutineDay[] }) {
  const { t, i18n } = useTranslation();
  const c = themes[useScheme()];
  const weekday = (date: string, style: "short" | "long") =>
    new Intl.DateTimeFormat(i18n.language, { weekday: style, timeZone: "UTC" }).format(
      new Date(`${date}T00:00:00Z`),
    );
  return (
    <View style={{ gap: 8 }}>
      <Text variant="eyebrow" tone="muted">
        {t("routines.card.week.title")}
      </Text>
      <View className="flex-row" style={{ gap: 6 }}>
        {Array.from({ length: STRIP_DAYS }, (_, i) => {
          const date = addDays(today, i - STRIP_DAYS + 1);
          const day = days.find((d) => d.date === date);
          const state = stripState(day);
          const isToday = date === today;
          const name = isToday ? t("routines.card.week.today") : weekday(date, "long");
          const label = t(`routines.card.week.${state}`, {
            day: name,
            done: day?.done ?? 0,
            target: day?.target ?? 0,
          });
          return (
            <View key={date} className="flex-1 items-center" style={{ gap: 4, minWidth: 0 }}>
              <View
                role="img"
                aria-label={label}
                accessibilityLabel={label}
                className="items-center justify-center self-stretch overflow-hidden"
                style={{
                  height: HEIGHT,
                  borderRadius: 8,
                  backgroundColor:
                    state === "full"
                      ? c.primary
                      : state === "off"
                        ? "transparent"
                        : isToday
                          ? c.surface
                          : c["surface-2"],
                  ...(isToday && state !== "full"
                    ? { borderWidth: 2, borderStyle: "dashed", borderColor: c["border-strong"] }
                    : {}),
                }}
              >
                {state === "full" ? (
                  <Icon icon="confirm" size={14} strokeWidth={3} color={c["on-primary"]} />
                ) : state === "off" ? (
                  <View
                    style={{
                      width: 10,
                      height: 2,
                      borderRadius: 1,
                      backgroundColor: c["ink-muted"],
                    }}
                  />
                ) : state === "partial" && day !== undefined ? (
                  <View
                    className="absolute inset-x-0 bottom-0"
                    style={{
                      height: `${Math.round((day.done / day.target) * 100)}%`,
                      backgroundColor: c.primary,
                    }}
                  />
                ) : null}
              </View>
              <Text
                variant="meta"
                tone={isToday ? "default" : "muted"}
                weight={isToday ? 700 : 400}
                numberOfLines={1}
                aria-hidden
                style={{ fontSize: 12 }}
              >
                {isToday ? name : weekday(date, "short")}
              </Text>
            </View>
          );
        })}
      </View>
    </View>
  );
}
