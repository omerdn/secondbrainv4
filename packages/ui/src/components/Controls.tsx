import type { ReactNode } from "react";
import { type PressableProps, View, type ViewStyle } from "react-native";

import { cx } from "../cx";
import { useEffects } from "../effects";
import { pressState, webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { type SemanticColorName, themes } from "../tokens";
import { Icon } from "./IconButton";
import { StatePressable } from "./StatePressable";
import { Text } from "./Text";

type BaseProps = Omit<PressableProps, "children" | "style" | "onPress">;

export type CheckState = boolean | "mixed";

export interface CheckboxProps extends BaseProps {
  checked: CheckState;
  onChange: (next: boolean) => void;
  /** Visible label beside the box; also its accessible name. */
  label: string;
  /** Keeps the label for screen readers only. */
  hideLabel?: boolean;
  className?: string;
}

/** A 20 px box in a 44 px target: empty, checked or partly checked ("Kısmen"). */
export function Checkbox({
  checked,
  onChange,
  label,
  hideLabel = false,
  disabled,
  className,
  ...rest
}: CheckboxProps) {
  const c = themes[useScheme()];
  const on = checked !== false;
  return (
    <StatePressable
      accessibilityRole="checkbox"
      accessibilityLabel={label}
      accessibilityState={{ checked, disabled: disabled === true }}
      aria-checked={checked}
      disabled={disabled}
      onPress={() => onChange(checked !== true)}
      className={cx("min-h-11 flex-row items-center gap-3", hideLabel && "min-w-11", className)}
      style={webTransition()}
      {...rest}
    >
      {(state) => {
        const { hovered, pressed } = pressState(state);
        const box: ViewStyle = {
          width: 20,
          height: 20,
          borderRadius: 6,
          alignItems: "center",
          justifyContent: "center",
          borderWidth: on ? 0 : 2,
          borderColor: hovered ? c.primary : c["ink-disabled"],
          backgroundColor: on ? (pressed ? c["primary-active"] : c.primary) : "transparent",
          opacity: disabled === true ? 0.5 : 1,
          ...webTransition(),
        };
        return (
          <>
            <View style={box}>
              {checked === "mixed" ? (
                <View
                  testID="checkbox-mixed"
                  style={{
                    width: 10,
                    height: 2.5,
                    borderRadius: 2,
                    backgroundColor: c["on-primary"],
                  }}
                />
              ) : checked ? (
                <Icon icon="confirm" size={14} color={c["on-primary"]} />
              ) : null}
            </View>
            {hideLabel ? null : <Text variant="body">{label}</Text>}
          </>
        );
      }}
    </StatePressable>
  );
}

export interface SwitchProps extends BaseProps {
  value: boolean;
  onChange: (next: boolean) => void;
  label: string;
  hideLabel?: boolean;
  className?: string;
}

/** A 48 × 28 switch ("Anahtar"), knob 22 px, in a 44 px target. */
export function Switch({
  value,
  onChange,
  label,
  hideLabel = false,
  disabled,
  className,
  ...rest
}: SwitchProps) {
  const c = themes[useScheme()];
  return (
    <StatePressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked: value, disabled: disabled === true }}
      aria-checked={value}
      disabled={disabled}
      onPress={() => onChange(!value)}
      className={cx("min-h-11 flex-row items-center gap-3", className)}
      style={webTransition()}
      {...rest}
    >
      {(state) => {
        const { hovered } = pressState(state);
        return (
          <>
            {hideLabel ? null : (
              <Text variant="body" className="flex-1">
                {label}
              </Text>
            )}
            <View
              style={{
                width: 48,
                height: 28,
                padding: 3,
                borderRadius: 999,
                flexDirection: "row",
                justifyContent: value ? "flex-end" : "flex-start",
                backgroundColor: value
                  ? hovered
                    ? c["primary-hover"]
                    : c.primary
                  : hovered
                    ? c["border-hover"]
                    : c["border-strong"],
                opacity: disabled === true ? 0.5 : 1,
                ...webTransition(),
              }}
            >
              <View
                style={{
                  width: 22,
                  height: 22,
                  borderRadius: 11,
                  backgroundColor: c["switch-knob"],
                }}
              />
            </View>
          </>
        );
      }}
    </StatePressable>
  );
}

export interface Segment<T extends string> {
  value: T;
  label: string;
  icon?: ReactNode;
}

export interface SegmentedControlProps<T extends string> {
  /** Accessible name of the group, e.g. "Görünüm". */
  label: string;
  segments: readonly Segment<T>[];
  value: T;
  onChange: (next: T) => void;
  className?: string;
}

/** A group of mutually exclusive choices on a sunken track; the chosen one rises. */
export function SegmentedControl<T extends string>({
  label,
  segments,
  value,
  onChange,
  className,
}: SegmentedControlProps<T>) {
  const c = themes[useScheme()];
  const fx = useEffects();
  return (
    <View
      accessibilityRole="radiogroup"
      accessibilityLabel={label}
      className={cx("flex-row self-start", className)}
      style={{ backgroundColor: c["segmented-bg"], borderRadius: 12, padding: 4 }}
    >
      {segments.map((segment) => {
        const selected = segment.value === value;
        return (
          <StatePressable
            key={segment.value}
            accessibilityRole="radio"
            accessibilityLabel={segment.label}
            accessibilityState={{ selected, checked: selected }}
            aria-pressed={selected}
            onPress={() => onChange(segment.value)}
            className="flex-row items-center"
            style={(state) => {
              const { hovered } = pressState(state);
              return {
                height: 36,
                gap: 6,
                paddingHorizontal: 12,
                borderRadius: 9,
                backgroundColor: selected ? c.surface : hovered ? c["surface-2"] : "transparent",
                boxShadow: selected ? fx.shadowSegment : undefined,
                ...webTransition(),
              };
            }}
          >
            {segment.icon}
            <Text variant="small" weight={600} tone={selected ? "default" : "muted"}>
              {segment.label}
            </Text>
          </StatePressable>
        );
      })}
    </View>
  );
}

export interface FilterPillProps extends BaseProps {
  label: string;
  selected: boolean;
  onPress: () => void;
  /** A count after the label (visual; put it in `accessibilityLabel` too). */
  count?: number;
  className?: string;
}

/** A 32 px quick filter; the chosen one turns dark ("Seçili"). */
export function FilterPill({
  label,
  selected,
  onPress,
  count,
  disabled,
  className,
  accessibilityLabel,
  ...rest
}: FilterPillProps) {
  const c = themes[useScheme()];
  return (
    <StatePressable
      accessibilityRole="button"
      accessibilityLabel={accessibilityLabel ?? label}
      accessibilityState={{ selected, disabled: disabled === true }}
      aria-pressed={selected}
      disabled={disabled}
      onPress={onPress}
      // 32 px drawn, 44 px to touch.
      hitSlop={6}
      className={cx("flex-row items-center", className)}
      style={(state) => {
        const { hovered, pressed } = pressState(state);
        return {
          height: 32,
          gap: 6,
          paddingHorizontal: 12,
          borderRadius: 999,
          borderWidth: 1,
          borderColor: selected ? c.ink : hovered ? c["border-hover"] : c.border,
          backgroundColor: selected ? c.ink : pressed ? c["surface-2"] : c.surface,
          opacity: disabled === true ? 0.5 : 1,
          ...webTransition(),
        };
      }}
      {...rest}
    >
      <Text
        variant="meta"
        weight={600}
        tone="inherit"
        style={{ color: selected ? c.surface : c.ink }}
      >
        {label}
      </Text>
      {count !== undefined ? (
        <Text
          variant="meta"
          weight={600}
          numeric
          tone="inherit"
          style={{ color: selected ? c.surface : c["ink-muted"] }}
        >
          {count}
        </Text>
      ) : null}
    </StatePressable>
  );
}

export type BadgeTone =
  "neutral" | "primary" | "amber" | "danger" | "gorev" | "rutin" | "hedef" | "not";

const badgeColors: Record<BadgeTone, [SemanticColorName, SemanticColorName]> = {
  neutral: ["surface-2", "ink-2"],
  primary: ["primary-soft", "primary-ink"],
  amber: ["amber-soft", "amber-ink"],
  danger: ["danger-soft", "danger-ink"],
  gorev: ["type-gorev-soft", "type-gorev"],
  rutin: ["type-rutin-soft", "type-rutin"],
  hedef: ["type-hedef-soft", "type-hedef"],
  not: ["type-not-soft", "type-not"],
};

export interface BadgeProps {
  label: string;
  tone?: BadgeTone;
  /** Screen-reader text when the label alone is a bare number ("3 görev"). */
  accessibilityLabel?: string;
  className?: string;
}

/** A small pill: a count in the menu, a type, a state. Never color alone: it always has text. */
export function Badge({ label, tone = "primary", accessibilityLabel, className }: BadgeProps) {
  const c = themes[useScheme()];
  const [bg, fg] = badgeColors[tone];
  return (
    <View
      accessibilityLabel={accessibilityLabel}
      className={cx("self-start", className)}
      style={{
        backgroundColor: c[bg],
        borderRadius: 999,
        paddingVertical: 1,
        paddingHorizontal: 8,
      }}
    >
      <Text
        variant="eyebrow"
        weight={700}
        numeric
        tone="inherit"
        style={{ color: c[fg], textTransform: "none", letterSpacing: 0 }}
      >
        {label}
      </Text>
    </View>
  );
}
