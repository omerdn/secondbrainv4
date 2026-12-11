import { useApi } from "@secondbrain/api-client/react";
import type {
  SessionDayStats,
  SessionItemScope,
  SessionStats,
  SessionSummary,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, Icon, IconButton, Text } from "@secondbrain/ui";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { deviceTimeZone, formatMoment, todayIn, useDateFormat } from "@/lib/dates";

import { useItemTitles } from "./itemTitles";
import { barShare, hoursAndMinutes, type Range, RANGES, rangeOf } from "./model";

/** "1 sa 20 dk", "45 dk": a total as the statistics show it. */
export function useDuration() {
  const { t } = useTranslation();
  return (ms: number) => {
    if (ms > 0 && ms < 60_000) return t("sessions.stats.underMinute");
    const { hours, minutes } = hoursAndMinutes(ms);
    return hours > 0
      ? t("sessions.stats.hoursMinutes", { hours, minutes })
      : t("sessions.stats.minutes", { minutes });
  };
}

/**
 * Work session statistics and history (PRD W5, §6.7) as side widgets of the session screen
 * (T7.6.14): totals, per day, per item and past sessions. Time is only counted, never completed.
 * `column`: cards in the narrow right column of wide screens. `sections`: under the session on
 * phones, each one folded until opened.
 */
export function SessionWidgets({ layout }: { layout: "column" | "sections" }) {
  const { t, i18n } = useTranslation();
  const dateFormat = useDateFormat();
  const api = useApi();
  const duration = useDuration();
  const [range, setRange] = useState<Range>(7);
  const { from, to } = rangeOf(todayIn(deviceTimeZone()), range);
  const stats = useQuery({
    queryKey: ["sessions", "stats", from, to],
    queryFn: () => api.sessions.stats({ from, to }),
  });
  const history = useInfiniteQuery({
    queryKey: ["sessions", "history"],
    initialPageParam: undefined as string | undefined,
    queryFn: ({ pageParam }) => api.sessions.history(pageParam),
    // A full page may have more behind it; the next page is what came before its oldest.
    getNextPageParam: (page: SessionSummary[]) =>
      page.length >= HISTORY_PAGE ? page.at(-1)?.created_at : undefined,
  });
  const sessions = history.data?.pages.flat() ?? [];
  const folds = layout === "sections";

  const statsBody = (render: (data: SessionStats) => ReactNode) =>
    stats.isPending ? (
      <Text tone="muted">{t("common.loading")}</Text>
    ) : stats.isError ? (
      <EmptyState
        title={t("sessions.stats.loadFailed")}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void stats.refetch();
          },
        }}
      />
    ) : (
      render(stats.data)
    );

  return (
    <View className="gap-3">
      <Widget title={t("sessions.widgets.totals")} folds={folds}>
        <View className="flex-row flex-wrap gap-2">
          {RANGES.map((days) => (
            <Pressable
              key={days}
              accessibilityRole="radio"
              accessibilityState={{ selected: range === days }}
              onPress={() => {
                setRange(days);
              }}
              className={`rounded-full border px-3 py-1.5 ${
                range === days ? "border-primary bg-primary/10" : "border-border"
              }`}
            >
              <Text variant="caption">{t("sessions.stats.lastDays", { count: days })}</Text>
            </Pressable>
          ))}
        </View>
        {statsBody((data) => (
          <View className="flex-row flex-wrap gap-3">
            <View className="min-w-28 flex-1 gap-1">
              <Text variant="caption" tone="muted">
                {t("sessions.stats.work")}
              </Text>
              <Text variant="heading" accessibilityLabel={t("sessions.stats.workTotal")}>
                {duration(data.work_ms)}
              </Text>
            </View>
            <View className="min-w-28 flex-1 gap-1">
              <Text variant="caption" tone="muted">
                {t("sessions.stats.breaks")}
              </Text>
              <Text variant="heading" accessibilityLabel={t("sessions.stats.breakTotal")}>
                {duration(data.break_ms)}
              </Text>
            </View>
          </View>
        ))}
      </Widget>

      <Widget title={t("sessions.stats.daily")} folds={folds}>
        {statsBody((data) => (
          <Days days={data.days} locale={i18n.language} duration={duration} />
        ))}
      </Widget>

      <Widget title={t("sessions.stats.byItem")} folds={folds}>
        <ItemTotals duration={duration} />
      </Widget>

      <Widget title={t("sessions.stats.history")} folds={folds}>
        {history.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : history.isError ? (
          <IconButton
            icon="retry"
            label={t("items.detail.retry")}
            onPress={() => {
              void history.refetch();
            }}
          />
        ) : sessions.length === 0 ? (
          <Text tone="muted">{t("sessions.stats.noSessions")}</Text>
        ) : (
          <>
            {sessions.map((session) => (
              <View key={session.id} className="gap-0.5 border-t border-border pt-2">
                <Text>
                  {formatMoment(session.created_at, dateFormat, i18n.language)}
                  {session.open ? ` · ${t("sessions.stats.open")}` : ""}
                </Text>
                <Text variant="caption" tone="muted">
                  {t("sessions.stats.sessionLine", {
                    work: duration(session.work_ms),
                    breaks: duration(session.break_ms),
                    count: session.segments,
                  })}
                </Text>
              </View>
            ))}
            {history.hasNextPage ? (
              <View className="self-start">
                <Button
                  title={t("sessions.stats.more")}
                  variant="ghost"
                  size="sm"
                  disabled={history.isFetchingNextPage}
                  onPress={() => {
                    void history.fetchNextPage();
                  }}
                />
              </View>
            ) : null}
          </>
        )}
      </Widget>
    </View>
  );
}

/** One widget: a card; on phones its title folds and unfolds it (no hover, ADR-0012). */
function Widget({
  title,
  folds,
  children,
}: {
  title: string;
  folds: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(!folds);
  return (
    <Card className="gap-2">
      {folds ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={title}
          accessibilityState={{ expanded: open }}
          onPress={() => {
            setOpen(!open);
          }}
          className="min-h-8 flex-row items-center justify-between gap-2 active:opacity-70"
        >
          <Text className="font-semibold">{title}</Text>
          <Icon icon={open ? "collapse" : "expand"} size={16} tone="muted" />
        </Pressable>
      ) : (
        <Text accessibilityRole="header" className="font-semibold">
          {title}
        </Text>
      )}
      {open ? children : null}
    </Card>
  );
}

/** The server's history page size. */
const HISTORY_PAGE = 50;

function Days({
  days,
  locale,
  duration,
}: {
  days: readonly SessionDayStats[];
  locale: string;
  duration: (ms: number) => string;
}) {
  const busiest = Math.max(0, ...days.map((day) => day.work_ms));
  // Newest first: today on top.
  return (
    <View className="gap-2">
      {[...days].reverse().map((day) => (
        <View
          key={day.date}
          accessibilityLabel={`${formatDay(day.date, locale)}: ${duration(day.work_ms)}`}
          className="flex-row items-center gap-3"
        >
          <Text className="w-28" variant="caption" tone="muted">
            {formatDay(day.date, locale)}
          </Text>
          <View className="h-2 flex-1 overflow-hidden rounded-full bg-border">
            <View
              className="h-2 rounded-full bg-primary"
              style={{ width: `${Math.round(barShare(day.work_ms, busiest) * 100)}%` }}
            />
          </View>
          <Text className="w-20 text-right" variant="caption">
            {duration(day.work_ms)}
          </Text>
        </View>
      ))}
    </View>
  );
}

function formatDay(day: string, locale: string): string {
  return new Date(`${day}T00:00:00Z`).toLocaleDateString(locale, {
    timeZone: "UTC",
    weekday: "short",
    day: "numeric",
    month: "short",
  });
}

const SCOPES: readonly SessionItemScope[] = ["today", "week", "all"];

/** W5: work per item over today, this week or all time: total, sessions and the average. */
function ItemTotals({ duration }: { duration: (ms: number) => string }) {
  const { t } = useTranslation();
  const api = useApi();
  const [scope, setScope] = useState<SessionItemScope>("week");
  const totals = useQuery({
    queryKey: ["sessions", "stats", "items", scope],
    queryFn: () => api.sessions.itemStats(scope),
  });
  const ids = (totals.data?.items ?? []).flatMap((entry) =>
    entry.item_id === null ? [] : [entry.item_id],
  );
  const titles = useItemTitles(ids);
  return (
    <>
      <View className="flex-row flex-wrap gap-2">
        {SCOPES.map((each) => (
          <Pressable
            key={each}
            accessibilityRole="radio"
            accessibilityState={{ selected: scope === each }}
            onPress={() => {
              setScope(each);
            }}
            className={`rounded-full border px-3 py-1.5 ${
              scope === each ? "border-primary bg-primary/10" : "border-border"
            }`}
          >
            <Text variant="caption">{t(`sessions.stats.scopes.${each}`)}</Text>
          </Pressable>
        ))}
      </View>
      {totals.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : totals.isError ? (
        <EmptyState
          title={t("sessions.stats.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void totals.refetch();
            },
          }}
        />
      ) : totals.data.items.length === 0 ? (
        <Text tone="muted">{t("sessions.stats.noWork")}</Text>
      ) : (
        <View className="gap-2">
          {totals.data.items.map((entry) => {
            const title =
              entry.item_id === null
                ? t("sessions.stats.noItem")
                : (titles.get(entry.item_id)?.title ?? t("sessions.hiddenItem"));
            const detail = t("sessions.stats.itemLine", {
              count: entry.sessions,
              average: duration(entry.average_ms),
            });
            return (
              <View
                key={entry.item_id ?? "none"}
                accessibilityLabel={`${title}: ${duration(entry.work_ms)}, ${detail}`}
                className="gap-0.5"
              >
                <View className="flex-row justify-between gap-3">
                  <Text className="flex-1" numberOfLines={1}>
                    {title}
                  </Text>
                  <Text tone="muted">{duration(entry.work_ms)}</Text>
                </View>
                <Text variant="caption" tone="muted">
                  {detail}
                </Text>
              </View>
            );
          })}
        </View>
      )}
    </>
  );
}
