import { useEffect, useRef, useState } from "react";
import { ActivityIndicator, Platform, type PressableProps, Text, View } from "react-native";
import Svg, { Circle, Path } from "react-native-svg";

import { cx } from "../cx";
import { fontFor } from "../fonts";
import { pressState, webTransition } from "../interaction";
import { type IconGlyph, type IconMeaning, icons } from "../icons";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { TooltipBubble, useHoverIntent } from "./Tooltip";
import { textStyle } from "./Text";
import { StatePressable } from "./StatePressable";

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
      return colors["danger-ink"];
    case "muted":
      return colors["ink-subtle"];
    case "warning":
      return colors["amber-icon"];
    default:
      // Design icon buttons are quiet: secondary ink, darker on hover.
      return colors["ink-muted"];
  }
}

const letterStyle = {
  bold: "font-bold",
  italic: "italic font-semibold",
  strike: "line-through font-semibold",
  mono: "font-mono font-semibold",
} as const;

/**
 * Draws a dictionary meaning (PRD UX1) as design-language line art (ADR-0031): a 24-unit grid,
 * round caps and joins. Decorative: the control around it carries the label.
 */
export function Icon({
  icon,
  size = 20,
  color,
  tone = "default",
  strokeWidth = 1.8,
}: {
  icon: IconMeaning;
  size?: number;
  /** Overrides the tone colour. */
  color?: string;
  tone?: IconTone;
  /** Line weight in grid units (design: 1.8 in menus, 2–2.2 on small buttons). */
  strokeWidth?: number;
}) {
  const scheme = useScheme();
  const tint = color ?? toneColor(tone, scheme);
  const glyph: IconGlyph = icons[icon];
  if (glyph.kind === "path") {
    return (
      <Svg
        testID={`icon-${icon}`}
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke={tint}
        strokeWidth={strokeWidth}
        strokeLinecap="round"
        strokeLinejoin="round"
        // react-native-svg hands its props to the DOM on the web, which knows only `aria-hidden`.
        {...(Platform.OS === "web"
          ? { "aria-hidden": true }
          : { accessibilityElementsHidden: true, importantForAccessibility: "no" as const })}
      >
        {glyph.d.length > 0 ? <Path d={glyph.d} /> : null}
        {glyph.dots?.map(([cx, cy, r]) => (
          <Circle key={`${cx}-${cy}`} cx={cx} cy={cy} r={r} fill={tint} stroke="none" />
        ))}
      </Svg>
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
 * also appears as the design tooltip on long press, keyboard focus and after resting the pointer
 * 400 ms. The tooltip only repeats the name, so nothing depends on hover (ADR-0012).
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
  const [hovered, setHovered] = useState(false);
  const hoverHint = useHoverIntent(hovered);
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
  const colors = themes[scheme];
  const tint = selected === true ? colors.primary : toneColor(tone, scheme);
  return (
    <View className="relative">
      <StatePressable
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
        onHoverIn={() => setHovered(true)}
        onHoverOut={() => setHovered(false)}
        className={cx(
          "flex-row items-center justify-center gap-1.5",
          boxClass[size],
          variant === "labeled" ? "px-2.5" : "px-1",
          inactive && "opacity-40",
          className,
        )}
        style={(state) => {
          const { hovered: over, pressed } = pressState(state);
          return {
            borderRadius: size === "lg" ? 12 : 10,
            backgroundColor:
              selected === true
                ? colors["primary-soft"]
                : pressed
                  ? colors["surface-pressed"]
                  : over
                    ? colors["surface-2"]
                    : "transparent",
            ...webTransition(tone === "danger" ? colors.danger : undefined),
          };
        }}
        {...rest}
      >
        {loading ? (
          <ActivityIndicator testID="icon-button-spinner" size="small" color={tint} />
        ) : (
          <Icon icon={icon} size={glyphSize[size]} color={tint} />
        )}
        {variant === "labeled" ? (
          <Text style={[textStyle(size === "sm" ? "small" : "body", 600), { color: tint }]}>
            {shortLabel ?? label}
          </Text>
        ) : null}
      </StatePressable>
      {badge !== undefined && badge > 0 ? (
        <View
          pointerEvents="none"
          testID="icon-button-badge"
          accessibilityElementsHidden
          importantForAccessibility="no-hide-descendants"
          className="absolute -right-1 -top-1 min-w-4 items-center rounded-full bg-primary px-1"
        >
          <Text
            className="text-on-primary"
            style={{ fontFamily: fontFor("body", 700), fontSize: 10, lineHeight: 16 }}
          >
            {badge > 99 ? "99+" : String(badge)}
          </Text>
        </View>
      ) : null}
      {(hint || focused || hoverHint) && variant === "icon" ? (
        <TooltipBubble label={label} testID="icon-button-hint" />
      ) : null}
    </View>
  );
}
