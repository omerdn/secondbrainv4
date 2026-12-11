import { Text as RNText, type TextProps as RNTextProps, type TextStyle } from "react-native";

import { cx } from "../cx";
import { fontFor } from "../fonts";
import { type TextStyleName, textStyles } from "../tokens";

/**
 * Design steps (`display` … `eyebrow`) and the older names, which now draw the nearest design
 * step: `title` → page, `heading` → section, `label` → a form label (small, semibold),
 * `caption` → meta. `eyebrow` is the design's uppercase label (`--text-label`).
 */
export type TextVariant =
  | "display"
  | "page"
  | "section"
  | "item"
  | "body"
  | "small"
  | "meta"
  | "eyebrow"
  | "title"
  | "heading"
  | "label"
  | "caption";

export type TextTone =
  | "default"
  | "strong"
  | "muted"
  | "subtle"
  | "primary"
  | "danger"
  | "success"
  | "amber"
  | "inherit";

const step: Record<TextVariant, { style: TextStyleName; weight?: number }> = {
  display: { style: "display" },
  page: { style: "page" },
  section: { style: "section" },
  item: { style: "item" },
  body: { style: "body" },
  small: { style: "small" },
  meta: { style: "meta" },
  eyebrow: { style: "label" },
  title: { style: "page" },
  heading: { style: "section" },
  label: { style: "small", weight: 600 },
  caption: { style: "meta" },
};

const toneClass: Record<TextTone, string | undefined> = {
  default: "text-ink",
  strong: "text-ink-2",
  muted: "text-ink-muted",
  subtle: "text-ink-subtle",
  primary: "text-primary-ink",
  danger: "text-danger-ink",
  success: "text-primary-ink",
  amber: "text-amber-ink",
  inherit: undefined,
};

/** The style of a design step at an optional weight: face, size, line height, tracking. */
export function textStyle(name: TextStyleName, weight?: number): TextStyle {
  const t = textStyles[name];
  const w = weight ?? t.weight;
  return {
    fontFamily: fontFor(t.font, w),
    fontSize: t.size,
    lineHeight: t.lineHeight,
    // Tracking is in em in the design; React Native wants px.
    letterSpacing: t.tracking === 0 ? undefined : t.tracking * t.size,
    textTransform: "uppercase" in t ? "uppercase" : undefined,
  };
}

export interface TextProps extends RNTextProps {
  variant?: TextVariant;
  tone?: TextTone;
  /** Overrides the step's weight with another face of the same family (400–700). */
  weight?: 400 | 500 | 600 | 700;
  /** Tabular figures, for counts and times that change in place. */
  numeric?: boolean;
  className?: string;
}

/** Text in the design type scale (ADR-0031). Titles and headings are headers to screen readers. */
export function Text({
  variant = "body",
  tone = "default",
  weight,
  numeric = false,
  className,
  accessibilityRole,
  style,
  ...rest
}: TextProps) {
  const { style: name, weight: stepWeight } = step[variant];
  const header = ["display", "page", "section", "title", "heading"].includes(variant);
  return (
    <RNText
      accessibilityRole={accessibilityRole ?? (header ? "header" : undefined)}
      className={cx(toneClass[tone], className)}
      style={[
        textStyle(name, weight ?? stepWeight),
        numeric ? { fontVariant: ["tabular-nums"] } : null,
        style,
      ]}
      {...rest}
    />
  );
}
