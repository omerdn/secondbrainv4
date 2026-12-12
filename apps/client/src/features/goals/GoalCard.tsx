import { useApi } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import {
  Button,
  Icon,
  StatePressable,
  Text,
  themes,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";
import Svg, { Circle } from "react-native-svg";

import { navItem } from "@/lib/shortcuts";
import { formatDay } from "@/lib/dates";
import { StatusLineText, useStatusLine } from "@/lib/items";

import { daysLeft, linkCounts, paceTone, percent } from "./model";

const TONE = { ahead: "primary", onTrack: "default", behind: "danger" } as const;

/** The actual progress as a ring (design: 64 px), the goal's color, the flag in the middle. */
function Ring({ share }: { share: number }) {
  const c = themes[useScheme()];
  const r = 28;
  const length = 2 * Math.PI * r;
  const filled = Math.min(1, Math.max(0, share));
  return (
    <View aria-hidden style={{ width: 64, height: 64 }}>
      <Svg width={64} height={64} viewBox="0 0 64 64">
        <Circle cx={32} cy={32} r={r} fill="none" stroke={c["type-hedef-soft"]} strokeWidth={6} />
        {filled > 0 ? (
          <Circle
            cx={32}
            cy={32}
            r={r}
            fill="none"
            stroke={c["type-hedef"]}
            strokeWidth={6}
            strokeLinecap="round"
            strokeDasharray={`${filled * length} ${length}`}
            transform="rotate(-90 32 32)"
          />
        ) : null}
      </Svg>
      <View className="absolute inset-0 items-center justify-center">
        <Icon icon="goal" size={20} color={c["type-hedef"]} />
      </View>
    </View>
  );
}

/**
 * A goal on the Goals page (design: Hedefler): its ring, dates, both indicators (PRD D4) and
 * what is linked. The detail shows each item's contribution (D6); the card opens it.
 */
export function GoalCard({
  item,
  today,
  onOpen,
}: {
  item: Item;
  today: string;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const line = useStatusLine(item.id);
  const goal = useQuery({ queryKey: ["goal", item.id], queryFn: () => api.goals.get(item.id) });
  const progress = useQuery({
    queryKey: ["goal", item.id, "progress", today],
    queryFn: () => api.goals.progress(item.id, today),
  });
  const counts = goal.data === undefined ? null : linkCounts(goal.data.links);
  const left = goal.data === undefined ? null : daysLeft(goal.data.end_date, today);
  const tone = progress.data === undefined ? null : paceTone(progress.data.pace);
  return (
    <View
      testID={`goal-card-${item.id}`}
      style={{
        gap: 20,
        padding: 24,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 16,
      }}
    >
      <StatePressable
        {...navItem("goal", item.id)}
        accessibilityRole="link"
        accessibilityLabel={item.title}
        onPress={onOpen}
        className="flex-row items-start"
        style={({ hovered }) => ({ gap: 16, opacity: hovered ? 0.85 : 1, ...webTransition() })}
      >
        <Ring share={progress.data?.actual ?? 0} />
        <View className="flex-1" style={{ gap: 6 }}>
          <Text variant="eyebrow" tone="inherit" style={{ color: c["type-hedef"] }}>
            {t("items.kinds.goal")}
          </Text>
          <Text variant="section" style={{ fontSize: 24, lineHeight: 30 }} numberOfLines={2}>
            {item.title}
          </Text>
          {goal.data === undefined || left === null ? null : (
            <View className="flex-row flex-wrap items-center" style={{ gap: 8 }}>
              <View
                className="flex-row items-center"
                style={{
                  gap: 6,
                  backgroundColor: c["surface-2"],
                  borderRadius: 8,
                  paddingHorizontal: 9,
                  paddingVertical: 3,
                }}
              >
                <Icon icon="calendar" size={14} color={c["ink-muted"]} />
                <Text variant="meta" weight={600} tone="muted">
                  {t("goals.dates", {
                    start: formatDay(goal.data.start_date),
                    end: formatDay(goal.data.end_date),
                  })}
                </Text>
              </View>
              <Text variant="meta" tone="muted">
                {goal.data.completed_at !== null
                  ? t("goals.page.completed")
                  : left < 0
                    ? t("goals.page.ended")
                    : left === 0
                      ? t("goals.page.lastDay")
                      : t("goals.page.daysLeft", { count: left })}
              </Text>
            </View>
          )}
          {line === null ? null : <StatusLineText line={line} today={today} />}
        </View>
      </StatePressable>
      {progress.data === undefined || tone === null ? (
        <Text variant="meta" tone={progress.isError ? "danger" : "muted"}>
          {progress.isError ? t("goals.progressFailed") : t("common.loading")}
        </Text>
      ) : (
        <View className="flex-row flex-wrap" style={{ columnGap: 16, rowGap: 4 }}>
          <Text weight={600} numeric>
            {t("goals.actual", { percent: percent(progress.data.actual) })}
          </Text>
          <Text weight={600} tone={TONE[tone]} numeric>
            {t("goals.pace", { percent: percent(progress.data.pace) })}
          </Text>
        </View>
      )}
      {counts === null ? null : counts.tasks + counts.routines + counts.other === 0 ? (
        <View
          className="flex-row flex-wrap items-center"
          style={{
            gap: 16,
            borderWidth: 1.5,
            borderStyle: "dashed",
            borderColor: c["border-strong"],
            borderRadius: 14,
            paddingVertical: 18,
            paddingHorizontal: 20,
          }}
        >
          <View style={{ flexGrow: 1, flexShrink: 1, flexBasis: 240 }}>
            <Text weight={600}>{t("goals.page.noLinks")}</Text>
            <Text variant="small" tone="muted">
              {t("goals.page.noLinksHint")}
            </Text>
          </View>
          <Button
            title={t("goals.addLink")}
            variant="secondary"
            size="dense"
            leading={<Icon icon="link" size={16} color={c.ink} />}
            onPress={onOpen}
          />
        </View>
      ) : (
        <View className="flex-row" style={{ gap: 12 }}>
          {(
            [
              ["tasks", counts.tasks],
              ["routines", counts.routines],
              ["other", counts.other],
            ] as const
          )
            .filter(([key, n]) => key !== "other" || n > 0)
            .map(([key, n]) => (
              <View
                key={key}
                style={{
                  flex: 1,
                  gap: 2,
                  backgroundColor: c.bg,
                  borderRadius: 12,
                  paddingVertical: 14,
                  paddingHorizontal: 16,
                }}
              >
                <Text variant="meta" tone="muted">
                  {t(`goals.page.linked.${key}`)}
                </Text>
                <Text variant="section" weight={700} numeric style={{ fontSize: 22 }}>
                  {String(n)}
                </Text>
              </View>
            ))}
        </View>
      )}
    </View>
  );
}
