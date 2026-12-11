import type { ComponentRef, ReactNode, Ref } from "react";
import {
  ActivityIndicator,
  type PressableProps,
  type TextStyle,
  View,
  type ViewStyle,
} from "react-native";

import { cx } from "../cx";
import { useEffects } from "../effects";
import { pressState, type PressState, webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { type SemanticColors, themes } from "../tokens";
import { StatePressable } from "./StatePressable";
import { Text } from "./Text";

/**
 * The five kinds of design language 1.0 (`EtkilesimDurumlari`): `primary` (one per area),
 * `secondary`, `quiet` (dismissable), `soft` (repeated, e.g. +1), `danger` (a filled
 * confirmation, as in the confirm dialog) and `dangerQuiet` (the text-like "Çöpe at").
 * `ghost` and `dangerOutline` are the older names of `quiet` and `dangerQuiet`.
 */
export type ButtonVariant =
  "primary" | "secondary" | "quiet" | "soft" | "danger" | "dangerQuiet" | "ghost" | "dangerOutline";

/** `md` 44 px (default touch target), `dense` 40 px (dense lists), `sm` 36 px (dialogs, chips). */
export type ButtonSize = "sm" | "dense" | "md";

type Kind = "primary" | "secondary" | "quiet" | "soft" | "danger" | "dangerQuiet";

const kindOf: Record<ButtonVariant, Kind> = {
  primary: "primary",
  secondary: "secondary",
  quiet: "quiet",
  soft: "soft",
  danger: "danger",
  dangerQuiet: "dangerQuiet",
  ghost: "quiet",
  dangerOutline: "dangerQuiet",
};

interface Look {
  bg: string;
  fg: string;
  border?: string;
  shadow?: string;
  scale?: number;
}

/** Colors per kind and state, value for value from the component sheet. */
export function buttonLook(
  kind: Kind,
  c: SemanticColors,
  s: PressState & { disabled: boolean },
  primaryHoverShadow: string,
): Look {
  const t = "transparent";
  switch (kind) {
    case "primary":
      if (s.disabled) return { bg: c["primary-disabled"], fg: c["on-primary-disabled"] };
      if (s.pressed) return { bg: c["primary-active"], fg: c["on-primary"], scale: 0.97 };
      if (s.hovered)
        return { bg: c["primary-hover"], fg: c["on-primary"], shadow: primaryHoverShadow };
      return { bg: c.primary, fg: c["on-primary"] };
    case "secondary":
      if (s.disabled) return { bg: c.bg, fg: c["ink-inactive"], border: c["segmented-bg"] };
      if (s.pressed)
        return { bg: c["surface-pressed"], fg: c.ink, border: c["border-strong"], scale: 0.97 };
      if (s.hovered) return { bg: c["surface-2"], fg: c.ink, border: c["border-strong"] };
      return { bg: c.surface, fg: c.ink, border: c.border };
    case "quiet":
      if (s.disabled) return { bg: t, fg: c["ink-disabled"] };
      if (s.pressed) return { bg: c["surface-pressed"], fg: c.ink, scale: 0.97 };
      if (s.hovered) return { bg: c["surface-2"], fg: c.ink };
      return { bg: t, fg: c["ink-muted"] };
    case "soft":
      if (s.disabled) return { bg: c["primary-disabled"], fg: c["on-primary-disabled"] };
      if (s.pressed)
        return { bg: c["primary-soft-active"], fg: c["primary-ink-strong"], scale: 0.94 };
      if (s.hovered) return { bg: c["primary-soft-hover"], fg: c["primary-ink-strong"] };
      return { bg: c["primary-soft"], fg: c["primary-ink"] };
    case "danger":
      if (s.disabled) return { bg: c["danger-soft"], fg: c["danger-ink-disabled"] };
      if (s.pressed) return { bg: c["danger-ink"], fg: c["on-primary"], scale: 0.97 };
      return { bg: c.danger, fg: c["on-primary"] };
    case "dangerQuiet":
      if (s.disabled) return { bg: t, fg: c["danger-ink-disabled"] };
      if (s.pressed)
        return { bg: c["danger-soft-active"], fg: c["danger-ink-active"], scale: 0.97 };
      if (s.hovered) return { bg: c["danger-soft"], fg: c["danger-ink"] };
      return { bg: t, fg: c["danger-ink"] };
  }
}

const height: Record<ButtonSize, number> = { sm: 36, dense: 40, md: 44 };

export interface ButtonProps extends Omit<PressableProps, "children" | "style"> {
  title: string;
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** Shows a spinner and blocks presses (e.g. while a mutation runs). */
  loading?: boolean;
  /** Text while loading, e.g. "Ekleniyor"; the title stays otherwise. */
  loadingTitle?: string;
  /** Optional element before the title (an icon). */
  leading?: ReactNode;
  className?: string;
  /** React 19 passes `ref` as a prop; e.g. to focus the cancel button of a confirmation. */
  ref?: Ref<ComponentRef<typeof View>>;
}

/**
 * Pressable button with the design's five states: default, hover (looks only, ADR-0012),
 * pressed, keyboard focus (the global focus ring) and disabled, plus loading.
 */
export function Button({
  title,
  variant = "primary",
  size = "md",
  loading = false,
  loadingTitle,
  disabled,
  leading,
  className,
  accessibilityLabel,
  ref,
  ...rest
}: ButtonProps) {
  const colors = themes[useScheme()];
  const fx = useEffects();
  const kind = kindOf[variant];
  const inactive = disabled === true || loading;
  const quietKind = kind === "quiet" || kind === "dangerQuiet";
  const looks = (state: PressState) =>
    buttonLook(kind, colors, { ...state, disabled: disabled === true }, fx.shadowPrimaryHover);
  return (
    <StatePressable
      ref={ref}
      accessibilityRole="button"
      accessibilityLabel={accessibilityLabel ?? title}
      accessibilityState={{ disabled: inactive, busy: loading }}
      aria-busy={loading}
      disabled={inactive}
      className={cx("flex-row items-center justify-center gap-2", className)}
      style={(state) => {
        const look = looks(pressState(state));
        const s: ViewStyle = {
          height: height[size],
          minWidth: kind === "soft" ? (size === "md" ? 64 : 56) : undefined,
          paddingHorizontal: size === "sm" ? 12 : quietKind ? 14 : 16,
          borderRadius: size === "md" ? 12 : 10,
          backgroundColor: look.bg,
          borderWidth: look.border === undefined ? 0 : 1,
          borderColor: look.border,
          boxShadow: look.shadow,
          transform: look.scale === undefined ? undefined : [{ scale: look.scale }],
          ...webTransition(kind === "danger" || kind === "dangerQuiet" ? colors.danger : undefined),
        };
        return s;
      }}
      {...rest}
    >
      {(state) => {
        const look = looks(pressState(state));
        const label: TextStyle = { color: look.fg };
        return (
          <>
            {loading ? (
              <ActivityIndicator testID="button-spinner" size="small" color={look.fg} />
            ) : leading !== undefined ? (
              <View>{leading}</View>
            ) : null}
            <Text
              variant={size === "md" ? "body" : "small"}
              weight={kind === "soft" ? 700 : 600}
              tone="inherit"
              numberOfLines={1}
              style={label}
            >
              {loading && loadingTitle !== undefined ? loadingTitle : title}
            </Text>
          </>
        );
      }}
    </StatePressable>
  );
}
