import { useApi } from "@secondbrain/api-client/react";
import type { Calendar, Item } from "@secondbrain/api-types";
import {
  Button,
  Card,
  EmptyState,
  IconButton,
  SegmentedControl,
  StatePressable,
  Text,
  themes,
  useBreakpoint,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { Screen } from "@/features/shell";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { useOpenItem } from "@/lib/detail";
import { kindLook, KindTile } from "@/lib/items";
import { navItem } from "@/lib/shortcuts";
import { useTagFilter } from "@/lib/tag-filter";

import {
  type CalendarView,
  type Entry,
  entriesByDay,
  filterCalendar,
  rangeFor,
  type Running,
  runningOn,
  runningThrough,
  shift,
  VIEWS,
  weeksOf,
} from "./model";

/** Entries a month cell lists before "+N". */
const CELL_ENTRIES = 3;

const asDate = (day: string) => new Date(`${day}T00:00:00Z`);

function formatDay(day: string, locale: string, options: Intl.DateTimeFormatOptions): string {
  return asDate(day).toLocaleDateString(locale, { timeZone: "UTC", ...options });
}

/** The calendar (PRD C1): day, week and month views of tasks, routines and goals. */
export function CalendarScreen() {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const openAny = useOpenItem();
  const today = todayIn(deviceTimeZone());
  const [view, setView] = useState<CalendarView>("month");
  const [anchor, setAnchor] = useState(today);
  const { from, to } = rangeFor(view, anchor);
  const { ids } = useTagFilter();
  const narrow = useCallback((data: Calendar) => filterCalendar(data, ids), [ids]);
  const calendar = useQuery({
    queryKey: ["calendar", from, to],
    queryFn: () => api.calendar.get(from, to),
    select: narrow,
  });
  const locale = i18n.language;
  const title =
    view === "month"
      ? formatDay(anchor, locale, { month: "long", year: "numeric" })
      : view === "week"
        ? `${formatDay(from, locale, { day: "numeric", month: "short" })} – ${formatDay(
            to,
            locale,
            {
              day: "numeric",
              month: "short",
              year: "numeric",
            },
          )}`
        : formatDay(anchor, locale, {
            weekday: "long",
            day: "numeric",
            month: "long",
            year: "numeric",
          });
  const openItem = (item: Item) => {
    openAny(item.kind, item.id);
  };
  const openDay = (day: string) => {
    setAnchor(day);
    setView("day");
  };

  return (
    <Screen title={t("nav.calendar")}>
      <View className="flex-row flex-wrap items-center gap-3">
        <Text variant="section" accessibilityRole="header" testID="calendar-title">
          {title}
        </Text>
        <View className="flex-row items-center gap-1">
          <IconButton
            icon="back"
            label={t("calendar.previous")}
            onPress={() => {
              setAnchor(shift(view, anchor, -1));
            }}
          />
          <IconButton
            icon="forward"
            label={t("calendar.next")}
            onPress={() => {
              setAnchor(shift(view, anchor, 1));
            }}
          />
          <Button
            title={t("calendar.today")}
            variant="secondary"
            size="sm"
            onPress={() => {
              setAnchor(today);
            }}
          />
        </View>
        <View className="md:ml-auto">
          <SegmentedControl
            label={t("nav.calendar")}
            segments={VIEWS.map((v) => ({ value: v, label: t(`calendar.views.${v}`) }))}
            value={view}
            onChange={setView}
          />
        </View>
      </View>

      {calendar.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : calendar.isError ? (
        <EmptyState
          title={t("calendar.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void calendar.refetch();
            },
          }}
        />
      ) : view === "month" ? (
        <View className="gap-3">
          <MonthGrid
            calendar={calendar.data}
            anchor={anchor}
            today={today}
            locale={locale}
            onDay={openDay}
          />
          <RunningCard
            title={t("calendar.runningThrough")}
            running={runningThrough(calendar.data, calendar.data.from, calendar.data.to)}
            onItem={openItem}
          />
        </View>
      ) : view === "week" ? (
        <WeekList
          calendar={calendar.data}
          today={today}
          locale={locale}
          onDay={openDay}
          onItem={openItem}
        />
      ) : (
        <DayList calendar={calendar.data} day={anchor} onItem={openItem} />
      )}
    </Screen>
  );
}

/** One item of a day: its kind's tile, title and why it is on that day. */
function CalendarRow({
  item,
  label,
  done,
  divided,
  onItem,
}: {
  item: Item;
  label: string;
  done: boolean;
  divided: boolean;
  onItem: (item: Item) => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  return (
    <StatePressable
      {...navItem(item.kind, item.id)}
      accessibilityRole="link"
      accessibilityLabel={`${label}: ${item.title}${done ? ` · ${t("calendar.done")}` : ""}`}
      onPress={() => {
        onItem(item);
      }}
      className="flex-row items-center"
      style={({ hovered }) => ({
        gap: 14,
        paddingVertical: 10,
        paddingHorizontal: 8,
        marginHorizontal: -8,
        borderRadius: 12,
        borderTopWidth: divided ? 1 : 0,
        borderTopColor: c.divider,
        backgroundColor: hovered ? c["surface-hover"] : "transparent",
        ...webTransition(),
      })}
    >
      <KindTile kind={item.kind} size={36} />
      <View className="flex-1">
        <Text
          variant="item"
          className={done ? "line-through" : undefined}
          tone={done ? "muted" : "default"}
          numberOfLines={2}
        >
          {item.title}
        </Text>
        <Text variant="meta" weight={400} tone="muted">
          {done ? `${label} · ${t("calendar.done")}` : label}
        </Text>
      </View>
    </StatePressable>
  );
}

function EntryRows({ entries, onItem }: { entries: Entry[]; onItem: (item: Item) => void }) {
  const { t } = useTranslation();
  return entries.map((entry, index) => (
    <CalendarRow
      key={entry.key}
      item={entry.item}
      label={t(`calendar.kinds.${entry.kind}`)}
      done={entry.done}
      divided={index > 0}
      onItem={onItem}
    />
  ));
}

/** Tasks and goals that run through the shown days without an entry on them (C1). */
function RunningCard({
  title,
  running,
  onItem,
}: {
  title: string;
  running: Running[];
  onItem: (item: Item) => void;
}) {
  const { t } = useTranslation();
  if (running.length === 0) return null;
  return (
    <Card className="gap-1">
      <Text variant="section">{title}</Text>
      {running.map((entry, index) => (
        <CalendarRow
          key={entry.item.id}
          item={entry.item}
          label={t(`calendar.runningKinds.${entry.kind}`)}
          done={entry.done}
          divided={index > 0}
          onItem={onItem}
        />
      ))}
    </Card>
  );
}

function DayList({
  calendar,
  day,
  onItem,
}: {
  calendar: Calendar;
  day: string;
  onItem: (item: Item) => void;
}) {
  const { t } = useTranslation();
  const entries = entriesByDay(calendar, day, day).get(day) ?? [];
  const running = runningOn(calendar, day);
  return (
    <View className="gap-3">
      <Card className="gap-1">
        {entries.length === 0 ? (
          <Text tone="muted">{t("calendar.emptyDay")}</Text>
        ) : (
          <EntryRows entries={entries} onItem={onItem} />
        )}
      </Card>
      <RunningCard title={t("calendar.running")} running={running} onItem={onItem} />
    </View>
  );
}

function WeekList({
  calendar,
  today,
  locale,
  onDay,
  onItem,
}: {
  calendar: Calendar;
  today: string;
  locale: string;
  onDay: (day: string) => void;
  onItem: (item: Item) => void;
}) {
  const { t } = useTranslation();
  const byDay = entriesByDay(calendar, calendar.from, calendar.to);
  return (
    <View className="gap-3">
      {[...byDay.entries()].map(([day, entries]) => (
        <Card key={day} className="gap-1">
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={t("calendar.openDay", {
              day: formatDay(day, locale, { weekday: "long", day: "numeric", month: "long" }),
            })}
            onPress={() => {
              onDay(day);
            }}
          >
            <Text variant="small" weight={600} tone={day === today ? "primary" : "default"}>
              {formatDay(day, locale, { weekday: "long", day: "numeric", month: "short" })}
            </Text>
          </Pressable>
          {entries.length === 0 ? (
            <Text variant="meta" tone="muted">
              {t("calendar.nothing")}
            </Text>
          ) : (
            <EntryRows entries={entries} onItem={onItem} />
          )}
        </Card>
      ))}
      <RunningCard
        title={t("calendar.runningThrough")}
        running={runningThrough(calendar, calendar.from, calendar.to)}
        onItem={onItem}
      />
    </View>
  );
}

function MonthGrid({
  calendar,
  anchor,
  today,
  locale,
  onDay,
}: {
  calendar: Calendar;
  anchor: string;
  today: string;
  locale: string;
  onDay: (day: string) => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const byDay = entriesByDay(calendar, calendar.from, calendar.to);
  const weeks = weeksOf(calendar.from, calendar.to);
  const month = anchor.slice(0, 7);
  const names = (weeks[0] ?? []).map((day) => formatDay(day, locale, { weekday: "short" }));
  // A phone's cells are too narrow for titles: a dot per item, in its kind's color.
  const compact = useBreakpoint() === "compact";
  return (
    <View
      className="overflow-hidden"
      style={{
        borderRadius: 16,
        borderWidth: 1,
        borderColor: c.border,
        backgroundColor: c.surface,
      }}
    >
      <View className="flex-row" style={{ backgroundColor: c["surface-hover"] }}>
        {names.map((name) => (
          <Text
            key={name}
            variant="eyebrow"
            tone="subtle"
            className="flex-1 text-center"
            style={{ paddingVertical: 10 }}
          >
            {name}
          </Text>
        ))}
      </View>
      {weeks.map((week) => (
        <View
          key={week[0]}
          className="flex-row"
          style={{ borderTopWidth: 1, borderTopColor: c.divider }}
        >
          {week.map((day, index) => {
            const entries = byDay.get(day) ?? [];
            const inMonth = day.startsWith(month);
            const shown = entries.slice(0, CELL_ENTRIES);
            const more = entries.length - shown.length;
            return (
              <StatePressable
                key={day}
                accessibilityRole="button"
                accessibilityLabel={t("calendar.cell", {
                  day: formatDay(day, locale, { day: "numeric", month: "long" }),
                  count: entries.length,
                })}
                onPress={() => {
                  onDay(day);
                }}
                className="flex-1"
                style={({ hovered }) => ({
                  gap: 3,
                  minWidth: 0,
                  minHeight: compact ? 64 : 112,
                  padding: compact ? 4 : 6,
                  borderLeftWidth: index === 0 ? 0 : 1,
                  borderLeftColor: c.divider,
                  backgroundColor: hovered
                    ? c["surface-hover"]
                    : inMonth
                      ? "transparent"
                      : c["surface-sunken"],
                  ...webTransition(),
                })}
              >
                <View
                  className="items-center justify-center self-start"
                  style={{
                    minWidth: 24,
                    height: 24,
                    borderRadius: 12,
                    backgroundColor: day === today ? c.primary : "transparent",
                  }}
                >
                  <Text
                    variant="meta"
                    weight={day === today ? 700 : 500}
                    tone="inherit"
                    numeric
                    style={{
                      color:
                        day === today ? c["on-primary"] : inMonth ? c["ink-2"] : c["ink-subtle"],
                    }}
                  >
                    {Number(day.slice(8))}
                  </Text>
                </View>
                {compact ? (
                  <View className="flex-row flex-wrap" style={{ gap: 3, paddingHorizontal: 4 }}>
                    {shown.map((entry) => (
                      <View
                        key={entry.key}
                        style={{
                          width: 6,
                          height: 6,
                          borderRadius: 3,
                          backgroundColor: entry.done
                            ? c["border-strong"]
                            : c[kindLook(entry.item.kind).fg],
                        }}
                      />
                    ))}
                  </View>
                ) : (
                  shown.map((entry) => {
                    const look = kindLook(entry.item.kind);
                    return (
                      <View
                        key={entry.key}
                        style={{
                          borderRadius: 6,
                          paddingHorizontal: 6,
                          paddingVertical: 1,
                          backgroundColor: entry.done ? c["surface-2"] : c[look.bg],
                        }}
                      >
                        <Text
                          variant="meta"
                          weight={500}
                          numberOfLines={1}
                          tone="inherit"
                          className={entry.done ? "line-through" : undefined}
                          style={{
                            fontSize: 12,
                            lineHeight: 18,
                            color: entry.done ? c["ink-muted"] : c[look.fg],
                          }}
                        >
                          {entry.item.title}
                        </Text>
                      </View>
                    );
                  })
                )}
                {more > 0 ? (
                  <Text
                    variant="meta"
                    weight={600}
                    tone="muted"
                    numberOfLines={1}
                    style={{ fontSize: 12, lineHeight: 16, paddingHorizontal: compact ? 4 : 6 }}
                  >
                    {compact ? `+${String(more)}` : t("calendar.more", { count: more })}
                  </Text>
                ) : null}
              </StatePressable>
            );
          })}
        </View>
      ))}
    </View>
  );
}
