/**
 * Tailwind preset for NativeWind (ADR-0017). Colors point at the theme's CSS variables, so a
 * class such as `bg-background` follows the light/dark theme and `bg-team` follows the current
 * team without `dark:` variants or per-team classes.
 */

import { colorVar } from "./theme";
import {
  breakpoints,
  fontFaces,
  fontFallbacks,
  fontFamily,
  fontSize,
  fontWeight,
  radius,
  semanticColorNames,
  spacing,
} from "./tokens";

const px = (n: number) => `${n}px`;

/** `--dur-*` of the hand-off package (mirrors `motion` in motion.ts, which imports React Native). */
const motionMs = { fast: 150, base: 200, page: 240 } as const;

function colorFromVar(name: string): string {
  return `rgb(var(${colorVar(name)}) / <alpha-value>)`;
}

const colors: Record<string, string> = {
  transparent: "transparent",
  current: "currentColor",
};
for (const name of [...semanticColorNames, "team", "team-foreground"]) {
  colors[name] = colorFromVar(name);
}

const weightNames: Record<number, string> = { 500: "medium", 600: "semibold", 700: "bold" };

/**
 * `font-display`, `font-body`, `font-editor` (the face's default weight) and
 * `font-body-semibold`-style classes for the other weights (ADR-0031). A weight is a family of
 * its own, so these replace `font-semibold` with the design faces.
 */
function designFontFamilies(): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  const defaults = { display: 600, body: 400, editor: 400 } as const;
  for (const [role, faces] of Object.entries(fontFaces) as [
    keyof typeof fontFaces,
    Record<number, string>,
  ][]) {
    const fallbacks = fontFallbacks[role].split(", ");
    for (const [weight, family] of Object.entries(faces)) {
      const w = Number(weight);
      const key = w === defaults[role] ? role : `${role}-${weightNames[w] ?? weight}`;
      out[key] = [family, ...fallbacks];
    }
  }
  return out;
}

/** Tailwind `theme` built from the tokens. Exported for tests. */
export const presetTheme = {
  // Replace (not extend) so only token values exist: no stray `bg-blue-500`.
  colors,
  spacing: Object.fromEntries(Object.entries(spacing).map(([k, v]) => [k, px(v)])),
  borderRadius: {
    ...Object.fromEntries(Object.entries(radius).map(([k, v]) => [k, px(v)])),
    DEFAULT: px(radius.md),
  },
  fontFamily: {
    sans: [...fontFamily.sans],
    mono: [...fontFamily.mono],
    ...designFontFamilies(),
  },
  fontSize: Object.fromEntries(
    Object.entries(fontSize).map(([k, [size, lineHeight]]): [string, [string, string]] => [
      k,
      [px(size), px(lineHeight)],
    ]),
  ),
  fontWeight: { ...fontWeight },
  // Not replaced, so Tailwind's own `duration-150` stays; these add the design names.
  extend: {
    transitionDuration: {
      fast: `${motionMs.fast}ms`,
      base: `${motionMs.base}ms`,
      page: `${motionMs.page}ms`,
    },
    transitionTimingFunction: { out: "cubic-bezier(.2, .8, .2, 1)" },
  },
  screens: Object.fromEntries(Object.entries(breakpoints).map(([k, v]) => [k, px(v)])),
};

const preset = {
  content: [],
  // Colors switch through CSS variables, not `dark:` variants. "class" lets NativeWind's
  // colorScheme be set manually (a later theme toggle) instead of following only the media query.
  darkMode: "class" as const,
  theme: presetTheme,
};

export default preset;
