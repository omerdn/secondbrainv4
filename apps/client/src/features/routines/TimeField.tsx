import { cx, IconButton, Text, textStyle, themes, useScheme } from "@secondbrain/ui";
import { type ComponentRef, type ReactNode, useRef } from "react";
import { useTranslation } from "react-i18next";
import { TextInput, type TextInputKeyPressEvent, View } from "react-native";

import { splitHourDigits, stepUnit, timeDigits } from "./recurrence";

type Unit = "hour" | "minute";

const MAX: Record<Unit, number> = { hour: 23, minute: 59 };

/**
 * A reminder time as two fields, hour (00–23) and minute (00–59) (PRD R13, T7.7.11). Each is
 * typed with digits, no ":" needed, or moved with its arrow buttons, the keyboard arrows or a
 * screen reader's adjust gesture. Two digits in the hour move on to the minute.
 */
export function TimeField({
  label,
  hour,
  minute,
  error,
  onChange,
  onSubmit,
  action,
}: {
  label: string;
  hour: string;
  minute: string;
  error?: string | undefined;
  onChange: (hour: string, minute: string) => void;
  onSubmit?: () => void;
  /** A control after the minute, e.g. the add button. */
  action?: ReactNode;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const minuteRef = useRef<ComponentRef<typeof TextInput>>(null);
  const set = (unit: Unit, value: string) => {
    if (unit === "hour") onChange(value, minute);
    else onChange(hour, value);
  };
  const step = (unit: Unit, delta: number) => {
    set(unit, stepUnit(unit === "hour" ? hour : minute, delta, MAX[unit]));
  };

  const field = (unit: Unit) => {
    const value = unit === "hour" ? hour : minute;
    const name = t(`routines.time.${unit}`);
    return (
      <View className="flex-row items-center gap-1">
        <TextInput
          style={[textStyle("body"), { width: 56, lineHeight: undefined, borderRadius: 12 }]}
          ref={unit === "minute" ? minuteRef : undefined}
          accessibilityLabel={`${label}: ${name}`}
          role="spinbutton"
          aria-valuemin={0}
          aria-valuemax={MAX[unit]}
          aria-valuenow={value === "" ? 0 : Number(value)}
          accessibilityActions={[{ name: "increment" }, { name: "decrement" }]}
          onAccessibilityAction={(event) => {
            step(unit, event.nativeEvent.actionName === "increment" ? 1 : -1);
          }}
          aria-invalid={error !== undefined}
          inputMode="numeric"
          keyboardType="number-pad"
          maxLength={unit === "minute" ? 2 : 4}
          placeholder={unit === "hour" ? "08" : "00"}
          placeholderTextColor={c["ink-subtle"]}
          value={value}
          selectTextOnFocus
          className={cx(
            "min-h-11 border bg-surface px-2 py-2 text-center text-ink",
            error !== undefined ? "border-danger" : "border-border",
          )}
          onChangeText={(raw) => {
            if (unit === "minute") {
              set("minute", timeDigits(raw));
              return;
            }
            // Typing on after two hour digits (e.g. "0730") carries the rest into the minute.
            const { hour: nextHour, minute: carried } = splitHourDigits(raw);
            onChange(nextHour, carried ?? minute);
            if (nextHour.length === 2) minuteRef.current?.focus();
          }}
          onKeyPress={(event: TextInputKeyPressEvent) => {
            const { key } = event.nativeEvent;
            if (key === "ArrowUp" || key === "ArrowDown") {
              event.preventDefault();
              step(unit, key === "ArrowUp" ? 1 : -1);
            }
          }}
          onSubmitEditing={onSubmit}
        />
        <View>
          <IconButton
            icon="collapse"
            size="sm"
            tone="muted"
            label={t(`routines.time.${unit}Up`)}
            onPress={() => {
              step(unit, 1);
            }}
          />
          <IconButton
            icon="expand"
            size="sm"
            tone="muted"
            label={t(`routines.time.${unit}Down`)}
            onPress={() => {
              step(unit, -1);
            }}
          />
        </View>
      </View>
    );
  };

  return (
    <View className="gap-1.5">
      <Text variant="small" weight={600}>
        {label}
      </Text>
      <View className="flex-row items-center gap-1">
        {field("hour")}
        <Text variant="section" accessibilityElementsHidden importantForAccessibility="no">
          :
        </Text>
        {field("minute")}
        {action}
      </View>
      {error !== undefined ? (
        <Text variant="meta" tone="danger" accessibilityLiveRegion="polite">
          {error}
        </Text>
      ) : null}
    </View>
  );
}
