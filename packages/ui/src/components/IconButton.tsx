import Ionicons from "@expo/vector-icons/Ionicons";
import { useEffect, useRef, useState } from "react";
import { ActivityIndicator, Pressable, type PressableProps, Text, View } from "react-native";

import { cx } from "../cx";
import { type IconGlyph, type IconMeaning, icons } from "../icons";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";

export type IconTone = "default" | "muted" | "primary" | "danger" | "warning";
export type IconButtonSize = "sm" | "md" | "lg";

const glyphSize: Record<IconButtonSize, number> = { sm: 16, md: 20, lg: 24 };
// Touch targets: 32 / 40 / 48 px. `sm` sits inside dense rows; md and lg meet the 40+ px norm.
const boxClass: Record<IconButtonSize, string> = {
  sm: "min-h-8 min-w-8",
  md: "min-h-10 min-w-10",
  lg: "min-h-12 min-w-12",
};

function toneColor(tone: IconTone, scheme: ReturnType<typeof useScheme>): string {
  const colors = themes[scheme];
  switch (tone) {
    case "primary":
      return colors.primary;
    case "danger":
      return colors.danger;
    case "muted":
      return colors.muted;
    case "warning":
      return colors.warning;
    default:
      return colors.foreground;
  }
}

const letterStyle = {
  bold: "font-bold",
  italic: "italic font-semibold",
  strike: "line-through font-semibold",
  mono: "font-mono font-semibold",
} as const;

/** Draws a dictionary meaning (PRD UX1). Decorative: the control around it carries the label. */
export function Icon({
  icon,
  size = 20,
  color,
  tone = "default",
}: {
  icon: IconMeaning;
  size?: number;
  /** Overrides the tone colour. */
  color?: string;
  tone?: IconTone;
}) {
  const scheme = useScheme();
  const tint = color ?? toneColor(tone, scheme);
  const glyph: IconGlyph = icons[icon];
  if (glyph.kind === "ion") {
    return (
      <Ionicons
        name={glyph.name}
        size={size}
        color={tint}
        accessibilityElementsHidden
        importantForAccessibility="no"
      />
    );
  }
  return (
    <Text
      accessibilityElementsHidden
      importantForAccessibility="no"
      className={cx(glyph.style !== undefined && letterStyle[glyph.style])}
      style={{ color: tint, fontSize: size * 0.8, lineHeight: size }}
    >
      {glyph.text}
    </Text>
  );
}

/** How long the long-press / focus hint stays up. */
export const ICON_HINT_MS = 1600;

export interface IconButtonProps extends Omit<PressableProps, "children" | "style"> {
  icon: IconMeaning;
  /** Required: the accessible name, and the hint shown on long press or keyboard focus. */
  label: string;
  size?: IconButtonSize;
  tone?: IconTone;
  /** A toggle that is on (bold active, panel open…). */
  selected?: boolean;
  loading?: boolean;
  /**
   * `icon`: the glyph alone. `labeled`: the glyph and a short visible label, for actions whose
   * glyph alone is not unambiguous on that screen (e.g. "+ Görev").
   */
  variant?: "icon" | "labeled";
  /** Visible text of the `labeled` variant; defaults to `label`. */
  shortLabel?: string;
  /**
   * A small count on the glyph (e.g. members). Visual only: put the count in `label` as well so
   * screen readers hear it.
   */
  badge?: number;
  className?: string;
}

/**
 * An icon-first action (PRD UX1, ADR-0028). The label is mandatory and is the accessible name; it
 * also appears as a small hint on long press and while the control has keyboard focus. Nothing
 * depends on hover (ADR-0012).
 */
export function IconButton({
  icon,
  label,
  size = "md",
  tone = "default",
  selected,
  loading = false,
  variant = "icon",
  shortLabel,
  badge,
  disabled,
  className,
  onLongPress,
  onFocus,
  onBlur,
  ...rest
}: IconButtonProps) {
  const scheme = useScheme();
  const inactive = disabled === true || loading;
  const [hint, setHint] = useState(false);
  const [focused, setFocused] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(
    () => () => {
      if (timer.current !== null) clearTimeout(timer.current);
    },
    [],
  );
  const flashHint = () => {
    setHint(true);
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      setHint(false);
    }, ICON_HINT_MS);
  };
  const tint = selected === true ? themes[scheme].primary : toneColor(tone, scheme);
  return (
    <View className="relative">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={label}
        accessibilityState={{
          disabled: inactive,
          busy: loading,
          ...(selected === undefined ? {} : { selected }),
        }}
        aria-pressed={selected}
        disabled={inactive}
        onLongPress={(event) => {
          flashHint();
          onLongPress?.(event);
        }}
        onFocus={(event) => {
          // Web: only keyboard focus shows the ring and the hint, not a mouse click.
          const target = (event as { nativeEvent?: { target?: unknown } } | undefined)?.nativeEvent
            ?.target as { matches?: (query: string) => boolean } | undefined;
          setFocused(typeof target?.matches !== "function" || target.matches(":focus-visible"));
          onFocus?.(event);
        }}
        onBlur={(event) => {
          setFocused(false);
          onBlur?.(event);
        }}
        className={cx(
          "flex-row items-center justify-center gap-1.5 rounded-md active:opacity-70",
          boxClass[size],
          variant === "labeled" ? "px-2.5" : "px-1",
          selected === true && "bg-primary/10",
          focused && "border-2 border-primary",
          inactive && "opacity-40",
          className,
        )}
        {...rest}
      >
        {loading ? (
          <ActivityIndicator testID="icon-button-spinner" size="small" color={tint} />
        ) : (
          <Icon icon={icon} size={glyphSize[size]} color={tint} />
        )}
        {variant === "labeled" ? (
          <Text
            className={cx("font-medium", size === "sm" ? "text-sm" : "text-base")}
            style={{ color: tint }}
          >
            {shortLabel ?? label}
          </Text>
        ) : null}
      </Pressable>
      {badge !== undefined && badge > 0 ? (
        <View
          pointerEvents="none"
          testID="icon-button-badge"
          accessibilityElementsHidden
          importantForAccessibility="no-hide-descendants"
          className="absolute -right-1 -top-1 min-w-4 items-center rounded-full bg-primary px-1"
        >
          <Text className="text-[10px] font-semibold leading-4 text-primary-foreground">
            {badge > 99 ? "99+" : String(badge)}
          </Text>
        </View>
      ) : null}
      {(hint || focused) && variant === "icon" ? (
        <View
          pointerEvents="none"
          testID="icon-button-hint"
          className="absolute left-1/2 top-full z-50 mt-1 -translate-x-1/2 rounded bg-foreground px-2 py-0.5"
        >
          <Text numberOfLines={1} className="text-xs text-background">
            {label}
          </Text>
        </View>
      ) : null}
    </View>
  );
}
