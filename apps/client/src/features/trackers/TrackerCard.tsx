import { useApi } from "@secondbrain/api-client/react";
import type { Item, Tracker } from "@secondbrain/api-types";
import {
  Icon,
  type IconMeaning,
  StatePressable,
  Text,
  themes,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { navItem } from "@/lib/shortcuts";
import { formatDay } from "@/lib/dates";
import { StatusLineText, useStatusLine } from "@/lib/items";

import { formatAmount, type Preset, presetOf, progressShare } from "./model";

type ThemeColor = keyof (typeof themes)["light"];

/** Each preset's tile on the page and on its trackers (design: Takipler, PRD K5). */
export const PRESET_LOOK: Record<
  Preset,
  { icon: IconMeaning; color: ThemeColor; soft: ThemeColor }
> = {
  accumulate: { icon: "add", color: "type-gorev", soft: "type-gorev-soft" },
  limit: { icon: "wallet", color: "type-rutin", soft: "type-rutin-soft" },
  count: { icon: "plusOne", color: "primary", soft: "primary-soft" },
  last: { icon: "tracker", color: "type-not", soft: "type-not-soft" },
  best: { icon: "star", color: "type-hedef", soft: "type-hedef-soft" },
};

/** "Her hafta en az 3 kez": the tracker's sentence, as the form writes it (K5). */
export function useTrackerSentence() {
  const { t, i18n } = useTranslation();
  return (tracker: Tracker) => {
    const period =
      tracker.period.type === "range"
        ? t("trackers.rangePhrase", {
            start: formatDay(tracker.period.start),
            end: formatDay(tracker.period.end),
          })
        : t(`trackers.periodPhrase.${tracker.period.type}`);
    return t(`trackers.sentence.${tracker.aggregation}`, {
      period,
      compare: tracker.direction === "limit" ? t("trackers.atMost") : t("trackers.atLeast"),
      target: formatAmount(tracker.target_value, i18n.language),
      unit: tracker.unit,
    }).trim();
  };
}

/**
 * A tracker on the Trackers page: its sentence, this period's value against the target and, for
 * a limit, what is left or how far it went over (PRD K1, K2). The card opens the history (K3).
 */
export function TrackerCard({ item, onOpen }: { item: Item; onOpen: () => void }) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const sentence = useTrackerSentence();
  const line = useStatusLine(item.id);
  const tracker = useQuery({
    queryKey: ["tracker", item.id],
    queryFn: () => api.trackers.get(item.id),
  });
  const summary = useQuery({
    queryKey: ["tracker", item.id, "summary"],
    queryFn: () => api.trackers.summary(item.id),
  });
  const preset = tracker.data === undefined ? null : presetOf(tracker.data);
  const look = PRESET_LOOK[preset ?? "accumulate"];
  const amount = (value: string) =>
    `${formatAmount(value, i18n.language)} ${tracker.data?.unit ?? ""}`.trim();
  const limit = tracker.data?.direction === "limit";
  const share =
    summary.data === undefined ? 0 : progressShare(summary.data.value, summary.data.target_value);
  return (
    <StatePressable
      {...navItem("tracker", item.id)}
      accessibilityRole="link"
      accessibilityLabel={item.title}
      onPress={onOpen}
      style={({ hovered }) => ({
        flexGrow: 1,
        gap: 16,
        padding: 20,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: hovered ? c["border-strong"] : c.border,
        borderRadius: 16,
        ...webTransition(),
      })}
    >
      <View className="flex-row items-center" style={{ gap: 14 }}>
        <View
          aria-hidden
          className="items-center justify-center"
          style={{
            width: 44,
            height: 44,
            borderRadius: 12,
            backgroundColor: c[look.soft],
          }}
        >
          <Icon icon={look.icon} size={20} color={c[look.color]} />
        </View>
        <View className="flex-1">
          <Text weight={700} style={{ fontSize: 17, lineHeight: 23 }} numberOfLines={2}>
            {item.title}
          </Text>
          {tracker.data === undefined ? null : (
            <Text variant="small" tone="muted">
              {sentence(tracker.data)}
            </Text>
          )}
          {line === null ? null : <StatusLineText line={line} />}
        </View>
      </View>
      {summary.data === undefined || tracker.data === undefined ? (
        <Text variant="meta" tone={summary.isError ? "danger" : "muted"}>
          {summary.isError ? t("trackers.page.summaryFailed") : t("common.loading")}
        </Text>
      ) : (
        <View style={{ gap: 8, backgroundColor: c.bg, borderRadius: 12, padding: 14 }}>
          <Text weight={600} numeric>
            {t(limit ? "trackers.usedOf" : "trackers.doneOf", {
              value: amount(summary.data.value ?? "0"),
              target: amount(summary.data.target_value),
            })}
          </Text>
          <View
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(Math.min(1, share) * 100)}
            style={{ height: 6, borderRadius: 3, backgroundColor: c.border, overflow: "hidden" }}
          >
            <View
              style={{
                width: `${String(Math.min(1, share) * 100)}%`,
                height: "100%",
                borderRadius: 3,
                backgroundColor: summary.data.over_limit ? c.danger : c.primary,
              }}
            />
          </View>
          {limit ? (
            summary.data.over_limit ? (
              <Text variant="meta" tone="danger">
                {t("trackers.overLimit", { value: amount(summary.data.exceeded_by) })}
              </Text>
            ) : (
              <Text variant="meta" tone="muted">
                {t("trackers.remaining", { value: amount(summary.data.remaining) })}
              </Text>
            )
          ) : null}
        </View>
      )}
    </StatePressable>
  );
}
