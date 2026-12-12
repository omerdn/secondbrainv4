import { IconButton, Input, Sheet, Text, cx } from "@secondbrain/ui";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { deviceTimeZone, todayIn } from "./days";
import { formatDayAs, isComplete, maskDayAs, monthGrid, parseDayAs } from "./format";
import { useDateFormat } from "./store";

export interface DateFieldProps {
  label: string;
  /** The day as `YYYY-MM-DD`, `""`, or what the user is still typing. */
  value: string;
  /**
   * Called with `YYYY-MM-DD` once the text is a real day, otherwise with the text as written, so
   * the form's own check still sees an unfinished or wrong day.
   */
  onChange: (value: string) => void;
  /** The form's message (required, end before start…); wins over the field's own warning. */
  error?: string | undefined;
  hint?: string | undefined;
}

/**
 * The one date field (PRD UX9, T7.7.10): the user types digits in their account's date format and
 * the separators appear; a complete but impossible day is flagged beside the field; the calendar
 * button picks a day from a month grid.
 */
export function DateField({ label, value, onChange, error, hint }: DateFieldProps) {
  const { t } = useTranslation();
  const format = useDateFormat();
  const [text, setText] = useState(() => formatDayAs(value, format));
  const [picking, setPicking] = useState(false);

  // A value set from outside (reset, loaded item) or a new format redraws the text. The field's
  // own changes come back unchanged, since a parsed day is written the way it was typed.
  useEffect(() => {
    setText(formatDayAs(value, format));
  }, [value, format]);

  const ownWarning =
    text !== "" && isComplete(text) && parseDayAs(text, format) === null
      ? t("dates.invalid")
      : undefined;

  return (
    <>
      <Input
        label={label}
        value={text}
        placeholder={t(`dates.pattern.${format}`)}
        inputMode="numeric"
        keyboardType="numbers-and-punctuation"
        maxLength={10}
        hint={hint}
        error={error ?? ownWarning}
        onChangeText={(raw) => {
          const masked = maskDayAs(raw, format);
          setText(masked);
          onChange(parseDayAs(masked, format) ?? masked);
        }}
        trailing={
          <IconButton
            icon="calendar"
            label={t("dates.openCalendar", { field: label })}
            tone="muted"
            onPress={() => {
              setPicking(true);
            }}
          />
        }
      />
      {picking ? (
        <CalendarSheet
          title={label}
          selected={parseDayAs(text, format)}
          onClose={() => {
            setPicking(false);
          }}
          onPick={(day) => {
            setPicking(false);
            setText(formatDayAs(day, format));
            onChange(day);
          }}
        />
      ) : null}
    </>
  );
}

function addMonths(month: string, delta: number): string {
  const [year, mon] = month.split("-").map(Number) as [number, number];
  const date = new Date(Date.UTC(year, mon - 1 + delta, 1));
  return date.toISOString().slice(0, 7);
}

/** A month grid in a sheet; Monday first, like the calendar screen. */
function CalendarSheet({
  title,
  selected,
  onClose,
  onPick,
}: {
  title: string;
  selected: string | null;
  onClose: () => void;
  onPick: (day: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const format = useDateFormat();
  const today = todayIn(deviceTimeZone());
  // Mounted on opening, so it starts at the chosen day's month.
  const [month, setMonth] = useState((selected ?? today).slice(0, 7));

  const weeks = monthGrid(month);
  const heading = new Intl.DateTimeFormat(i18n.language, {
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${month}-01T00:00:00Z`));
  // 2024-01-01 was a Monday.
  const weekdays = Array.from({ length: 7 }, (_, i) =>
    new Intl.DateTimeFormat(i18n.language, { weekday: "short", timeZone: "UTC" }).format(
      new Date(Date.UTC(2024, 0, 1 + i)),
    ),
  );

  return (
    <Sheet visible onClose={onClose} title={title} closeLabel={t("dates.close")}>
      <View className="gap-3">
        <View className="flex-row items-center justify-between">
          <IconButton
            icon="back"
            label={t("dates.previousMonth")}
            onPress={() => {
              setMonth(addMonths(month, -1));
            }}
          />
          <Text variant="small" weight={600} accessibilityRole="header">
            {heading}
          </Text>
          <IconButton
            icon="forward"
            label={t("dates.nextMonth")}
            onPress={() => {
              setMonth(addMonths(month, 1));
            }}
          />
        </View>
        <View className="flex-row">
          {weekdays.map((name) => (
            <Text key={name} variant="meta" tone="muted" className="flex-1 text-center">
              {name}
            </Text>
          ))}
        </View>
        {weeks.map((week, w) => (
          <View key={w} className="flex-row">
            {week.map((day, d) =>
              day === null ? (
                <View key={d} className="h-10 flex-1" />
              ) : (
                <Pressable
                  key={day}
                  accessibilityRole="button"
                  accessibilityLabel={formatDayAs(day, format)}
                  accessibilityState={{ selected: day === selected }}
                  className={cx(
                    "h-10 flex-1 items-center justify-center rounded-md",
                    day === selected ? "bg-primary" : day === today ? "border border-primary" : "",
                  )}
                  onPress={() => {
                    onPick(day);
                  }}
                >
                  <Text className={day === selected ? "text-on-primary" : ""}>
                    {Number(day.slice(8))}
                  </Text>
                </Pressable>
              ),
            )}
          </View>
        ))}
        <Pressable
          accessibilityRole="button"
          className="self-center px-3 py-2"
          onPress={() => {
            onPick(today);
          }}
        >
          <Text tone="primary">{t("dates.today")}</Text>
        </Pressable>
      </View>
    </Sheet>
  );
}
