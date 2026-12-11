import type { ReactNode } from "react";
import { View, type ViewProps, type ViewStyle } from "react-native";

import { cx } from "../cx";
import { useEffects } from "../effects";
import { pressState, webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { StatePressable } from "./StatePressable";

export interface CardProps extends Omit<ViewProps, "children"> {
  children: ReactNode;
  /** Makes the whole card pressable (e.g. opens the item). */
  onPress?: () => void;
  /** Screen-reader label when pressable. */
  accessibilityLabel?: string;
  /** `card`: 16 px corners (default). `board`: a board card, 14 px. `window`: 20 px. */
  shape?: "card" | "board" | "window";
  /** Invitation card: soft green fill, at most one on a screen (design "Vurgulu"). */
  accent?: boolean;
  className?: string;
}

const radius = { card: 16, board: 14, window: 20 } as const;

/**
 * A flat surface: 1 px border and the faintest shadow (design "Düz · kart"). Pressable when
 * `onPress` is given; hover then lifts it (looks only, ADR-0012) and pressing settles it.
 */
export function Card({
  children,
  onPress,
  className,
  accessibilityLabel,
  shape = "card",
  accent = false,
  style,
  ...rest
}: CardProps) {
  const c = themes[useScheme()];
  const fx = useEffects();
  const base: ViewStyle = {
    borderRadius: radius[shape],
    borderWidth: accent ? 0 : 1,
    borderColor: c.border,
    backgroundColor: accent ? c["primary-soft"] : c.surface,
    boxShadow: accent ? undefined : fx.shadowCard,
  };
  if (onPress !== undefined) {
    return (
      <StatePressable
        accessibilityRole="button"
        accessibilityLabel={accessibilityLabel}
        onPress={onPress}
        className={cx(shape === "board" ? "px-3.5 py-3" : "p-6", className)}
        style={(state) => {
          const { hovered, pressed } = pressState(state);
          return [
            base,
            hovered && !accent
              ? {
                  borderColor: c["border-strong"],
                  boxShadow: shape === "board" ? fx.shadowBoardHover : fx.shadowCardHover,
                }
              : null,
            pressed ? { transform: [{ scale: 0.99 }] } : null,
            webTransition(),
            style,
          ];
        }}
        {...rest}
      >
        {children}
      </StatePressable>
    );
  }
  return (
    <View
      accessibilityLabel={accessibilityLabel}
      className={cx(shape === "board" ? "px-3.5 py-3" : "p-6", className)}
      style={[base, style]}
      {...rest}
    >
      {children}
    </View>
  );
}
