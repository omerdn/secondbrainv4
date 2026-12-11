/**
 * Design tokens (ADR-0017, ADR-0031). The single source for colors, typography, spacing and
 * radii; the Tailwind preset and the runtime theme are both derived from here. Values come
 * unrounded from design language 1.0 (`design/tokens/tokens.css`); a test keeps them equal.
 */

/** A `#rrggbb` color. */
export type Hex = `#${string}`;

/** Raw palette. Components never use these directly; they use {@link SemanticColors}. */
export const palette = {
  white: "#ffffff",
  black: "#000000",
  gray: {
    50: "#f9fafb",
    100: "#f3f4f6",
    200: "#e5e7eb",
    300: "#d1d5db",
    400: "#9ca3af",
    500: "#6b7280",
    600: "#4b5563",
    700: "#374151",
    800: "#1f2937",
    900: "#111827",
    950: "#030712",
  },
  indigo: { 300: "#a5b4fc", 400: "#818cf8", 500: "#6366f1", 600: "#4f46e5", 700: "#4338ca" },
  red: { 400: "#f87171", 500: "#ef4444", 600: "#dc2626" },
  green: { 400: "#4ade80", 500: "#22c55e", 600: "#16a34a", 700: "#15803d" },
  amber: { 400: "#fbbf24", 500: "#f59e0b", 600: "#d97706" },
} as const satisfies Record<string, Hex | Record<number, Hex>>;

/**
 * Color roles of design language 1.0 (`design/tokens/tokens.css`, ADR-0031). A role's name is
 * the CSS variable's name in the hand-off package, so `--ink` there is `text-ink` here.
 */
export const designColorNames = [
  "bg",
  "surface",
  "surface-2",
  "surface-sunken",
  "surface-hover",
  "segmented-bg",
  "border",
  "border-strong",
  "border-hover",
  "divider",
  "ink",
  "ink-2",
  "ink-muted",
  "ink-subtle",
  "ink-disabled",
  "primary",
  "primary-hover",
  "primary-active",
  "on-primary",
  "primary-soft",
  "primary-soft-hover",
  "primary-soft-active",
  "primary-ink",
  "primary-ink-strong",
  "amber",
  "amber-soft",
  "amber-ink",
  "amber-icon",
  "danger",
  "danger-soft",
  "danger-soft-active",
  "danger-ink",
  "type-gorev",
  "type-gorev-soft",
  "type-rutin",
  "type-rutin-soft",
  "type-hedef",
  "type-hedef-soft",
  "type-not",
  "type-not-soft",
] as const;

export type DesignColorName = (typeof designColorNames)[number];

/** Day ("Gündüz", light) and evening ("Akşam", dark) values, as in the hand-off package. */
export const designThemes: Record<ColorScheme, Record<DesignColorName, Hex>> = {
  light: {
    bg: "#F7F4EE",
    surface: "#FFFFFF",
    "surface-2": "#F1ECE3",
    "surface-sunken": "#EFEAE1",
    "surface-hover": "#FBF9F5",
    "segmented-bg": "#EDE7DC",
    border: "#E6DFD3",
    "border-strong": "#D9D0C1",
    "border-hover": "#C9BFAE",
    divider: "#F0EBE2",
    ink: "#1E1B17",
    "ink-2": "#3D372F",
    "ink-muted": "#5E574D",
    "ink-subtle": "#6F675B",
    "ink-disabled": "#A39885",
    primary: "#2F6B4F",
    "primary-hover": "#265A42",
    "primary-active": "#1F4B37",
    "on-primary": "#FFFFFF",
    "primary-soft": "#E4EFE8",
    "primary-soft-hover": "#D3E6DA",
    "primary-soft-active": "#C2DCCB",
    "primary-ink": "#22513B",
    "primary-ink-strong": "#183D2C",
    amber: "#E9A23B",
    "amber-soft": "#FBF0DC",
    "amber-ink": "#7A4F0B",
    "amber-icon": "#9A6410",
    danger: "#B4432F",
    "danger-soft": "#FAEAE5",
    "danger-soft-active": "#F4D6CD",
    "danger-ink": "#9A3523",
    "type-gorev": "#2F5FA8",
    "type-gorev-soft": "#E6EDF8",
    "type-rutin": "#7A4F0B",
    "type-rutin-soft": "#FBF0DC",
    "type-hedef": "#7A4E9E",
    "type-hedef-soft": "#F1E9F7",
    "type-not": "#A23F6E",
    "type-not-soft": "#F8E8EF",
  },
  dark: {
    bg: "#16130F",
    surface: "#221E18",
    "surface-2": "#2B261F",
    "surface-sunken": "#1C1914",
    "surface-hover": "#2B261F",
    "segmented-bg": "#2B261F",
    border: "#3A342B",
    "border-strong": "#4A4337",
    "border-hover": "#5A5243",
    divider: "#2E2922",
    ink: "#F4EFE7",
    "ink-2": "#E2DACD",
    "ink-muted": "#BDB3A4",
    "ink-subtle": "#A39885",
    "ink-disabled": "#6F675B",
    primary: "#7CC6A0",
    "primary-hover": "#95D4B3",
    "primary-active": "#A9DFC2",
    "on-primary": "#0F2A1D",
    "primary-soft": "#1F3A2C",
    "primary-soft-hover": "#27493A",
    "primary-soft-active": "#2F5645",
    "primary-ink": "#A9DFC2",
    "primary-ink-strong": "#C6EBD6",
    amber: "#F0B14A",
    "amber-soft": "#3A2E1A",
    "amber-ink": "#F5C878",
    "amber-icon": "#F0B14A",
    danger: "#EE8E78",
    "danger-soft": "#3A221C",
    "danger-soft-active": "#4A2B23",
    "danger-ink": "#F2A592",
    "type-gorev": "#8DB2EE",
    "type-gorev-soft": "#1E2A3D",
    "type-rutin": "#F5C878",
    "type-rutin-soft": "#3A2E1A",
    "type-hedef": "#C6A3E6",
    "type-hedef-soft": "#2E2238",
    "type-not": "#EE9CC0",
    "type-not-soft": "#3A1F2C",
  },
};

/**
 * State colors the design draws in its component sheets (`EtkilesimDurumlari`) but not in
 * `tokens.css`: disabled fills, pressed surfaces, the inverse surface of tooltips and toasts.
 * Gündüz values are the sheet's own; the sheet has no Akşam version, so the Akşam values follow
 * the same mix over the Akşam palette (T7.8.3).
 */
export const stateColorNames = [
  "surface-pressed",
  "primary-disabled",
  "on-primary-disabled",
  "ink-inactive",
  "danger-ink-active",
  "danger-ink-disabled",
  "inverse",
  "inverse-2",
  "on-inverse",
  "on-inverse-muted",
  "inverse-accent",
  "switch-knob",
] as const;

export type StateColorName = (typeof stateColorNames)[number];

export const stateThemes: Record<ColorScheme, Record<StateColorName, Hex>> = {
  light: {
    "surface-pressed": "#E6DFD3",
    "primary-disabled": "#D7E3DC",
    "on-primary-disabled": "#5E7A6B",
    "ink-inactive": "#8A8174",
    "danger-ink-active": "#7E2B1C",
    "danger-ink-disabled": "#C79D93",
    inverse: "#1E1B17",
    "inverse-2": "#2B261F",
    "on-inverse": "#F4EFE7",
    "on-inverse-muted": "#BDB3A4",
    "inverse-accent": "#A9DFC2",
    "switch-knob": "#FFFFFF",
  },
  dark: {
    "surface-pressed": "#3A342B",
    "primary-disabled": "#344033",
    "on-primary-disabled": "#58836A",
    "ink-inactive": "#8A8170",
    "danger-ink-active": "#F7BDAF",
    "danger-ink-disabled": "#7A4C42",
    inverse: "#F4EFE7",
    "inverse-2": "#F1ECE3",
    "on-inverse": "#1E1B17",
    "on-inverse-muted": "#5E574D",
    "inverse-accent": "#22513B",
    "switch-knob": "#F4EFE7",
  },
};

/**
 * Role names from before design language 1.0. Until every screen moves to the design roles
 * (T7.8.18, removed in T7.8.19) each one points at the design role that takes its place, so
 * screens keep working and already wear the new palette.
 */
export const legacyColorNames = [
  "background",
  "surface-raised",
  "foreground",
  "muted",
  "primary-foreground",
  "danger-foreground",
  "success",
  "success-foreground",
  "warning",
  "warning-foreground",
] as const;

export type LegacyColorName = (typeof legacyColorNames)[number];

function legacyColors(scheme: ColorScheme): Record<LegacyColorName, Hex> {
  const d = designThemes[scheme];
  return {
    background: d.bg,
    "surface-raised": d.surface,
    foreground: d.ink,
    muted: d["ink-muted"],
    "primary-foreground": d["on-primary"],
    "danger-foreground": d["on-primary"],
    success: d.primary,
    "success-foreground": d["on-primary"],
    warning: d.amber,
    // Dark text on amber in both themes: ink by day, the page color by evening.
    "warning-foreground": scheme === "light" ? d.ink : d.bg,
  };
}

/** Every color role a theme defines: the design roles and, for now, the legacy names. */
export const semanticColorNames = [
  ...designColorNames,
  ...stateColorNames,
  ...legacyColorNames,
] as const;

export type SemanticColorName = (typeof semanticColorNames)[number];
export type SemanticColors = Record<SemanticColorName, Hex>;

export type ColorScheme = "light" | "dark";

/** The design language's names for the two schemes (PRD UX8): Gündüz and Akşam. */
export const schemeNames: Record<ColorScheme, "gunduz" | "aksam"> = {
  light: "gunduz",
  dark: "aksam",
};

/** Semantic colors per color scheme. */
export const themes: Record<ColorScheme, SemanticColors> = {
  light: { ...designThemes.light, ...stateThemes.light, ...legacyColors("light") },
  dark: { ...designThemes.dark, ...stateThemes.dark, ...legacyColors("dark") },
};

/**
 * Shadows, overlays and focus rings per scheme (`--shadow-*`, `--overlay*`, `--focus-ring`).
 * They are CSS `box-shadow` / color strings, applied with the `boxShadow` style that React
 * Native supports on every platform. The evening theme overrides only some of them.
 */
export interface Effects {
  shadowCard: string;
  shadowCardHover: string;
  shadowActiveNav: string;
  shadowPopover: string;
  shadowModal: string;
  shadowDrawer: string;
  focusRing: string;
  inputFocusRing: string;
  overlay: string;
  overlayLight: string;
  /** From the component sheet (not in `tokens.css`): hovered primary button. */
  shadowPrimaryHover: string;
  /** Hovered board card. */
  shadowBoardHover: string;
  /** A card being dragged. */
  shadowDrag: string;
  /** Confirmation dialog. */
  shadowDialog: string;
  /** Toast on the inverse surface. */
  shadowToast: string;
  /** The selected segment of a segmented control. */
  shadowSegment: string;
  /** Keyboard focus ring of a dangerous action. */
  focusRingDanger: string;
}

const dayEffects: Effects = {
  shadowCard: "0 1px 2px rgba(30, 27, 23, .04)",
  shadowCardHover: "0 6px 16px rgba(30, 27, 23, .08)",
  shadowActiveNav: "0 1px 2px rgba(30, 27, 23, .08)",
  shadowPopover: "0 12px 32px rgba(30, 27, 23, .14), 0 0 0 1px rgba(30, 27, 23, .06)",
  shadowModal: "0 24px 64px rgba(30, 27, 23, .28)",
  shadowDrawer: "-12px 0 40px rgba(30, 27, 23, .16)",
  focusRing: `0 0 0 2px ${designThemes.light.surface}, 0 0 0 4px ${designThemes.light.primary}`,
  inputFocusRing: `0 0 0 4px ${designThemes.light["primary-soft"]}`,
  overlay: "rgba(30, 27, 23, .42)",
  overlayLight: "rgba(30, 27, 23, .22)",
  shadowPrimaryHover: "0 4px 12px rgba(47, 107, 79, .25)",
  shadowBoardHover: "0 6px 16px rgba(30, 27, 23, .1)",
  shadowDrag: "0 16px 32px rgba(30, 27, 23, .2)",
  shadowDialog: "0 16px 40px rgba(30, 27, 23, .18), 0 0 0 1px rgba(30, 27, 23, .06)",
  shadowToast: "0 12px 32px rgba(30, 27, 23, .25)",
  shadowSegment: "0 1px 2px rgba(30, 27, 23, .1)",
  focusRingDanger: `0 0 0 2px ${designThemes.light.surface}, 0 0 0 4px ${designThemes.light.danger}`,
};

export const effects: Record<ColorScheme, Effects> = {
  light: dayEffects,
  dark: {
    ...dayEffects,
    shadowCard: "none",
    shadowCardHover: "0 6px 16px rgba(0, 0, 0, .35)",
    shadowPopover: "0 12px 32px rgba(0, 0, 0, .45), 0 0 0 1px rgba(244, 239, 231, .06)",
    shadowModal: "0 24px 64px rgba(0, 0, 0, .55)",
    focusRing: `0 0 0 2px ${designThemes.dark.surface}, 0 0 0 4px ${designThemes.dark.primary}`,
    inputFocusRing: `0 0 0 4px ${designThemes.dark["primary-soft"]}`,
    overlay: "rgba(0, 0, 0, .55)",
    shadowPrimaryHover: "0 4px 12px rgba(0, 0, 0, .35)",
    shadowBoardHover: "0 6px 16px rgba(0, 0, 0, .35)",
    shadowDrag: "0 16px 32px rgba(0, 0, 0, .5)",
    shadowDialog: "0 16px 40px rgba(0, 0, 0, .5), 0 0 0 1px rgba(244, 239, 231, .06)",
    shadowToast: "0 12px 32px rgba(0, 0, 0, .5)",
    shadowSegment: "0 1px 2px rgba(0, 0, 0, .4)",
    focusRingDanger: `0 0 0 2px ${designThemes.dark.surface}, 0 0 0 4px ${designThemes.dark.danger}`,
  },
};

/** Team color used when a team has none (or an invalid one). */
export const DEFAULT_TEAM_COLOR: Hex = palette.indigo[500];

/**
 * Font families for Tailwind `font-*` classes. Each loaded face is its own family on native
 * (`Figtree_600SemiBold`), so a weight is picked by family, never by `font-weight` (that would
 * fake bold on the web and do nothing on native). `sans` and `mono` are the system fonts.
 */
export const fontFamily = {
  sans: ["System", "ui-sans-serif", "system-ui", "sans-serif"],
  mono: ["ui-monospace", "Menlo", "monospace"],
} as const;

/** Design faces (ADR-0031): Bricolage Grotesque for titles, Figtree for text, Newsreader for notebook text. */
export const fontFaces = {
  display: {
    500: "BricolageGrotesque_500Medium",
    600: "BricolageGrotesque_600SemiBold",
    700: "BricolageGrotesque_700Bold",
  },
  body: {
    400: "Figtree_400Regular",
    500: "Figtree_500Medium",
    600: "Figtree_600SemiBold",
    700: "Figtree_700Bold",
  },
  editor: {
    400: "Newsreader_400Regular",
    500: "Newsreader_500Medium",
    600: "Newsreader_600SemiBold",
  },
} as const;

export type FontRole = keyof typeof fontFaces;

/** Web fallbacks while a face loads (`--font-*` in the hand-off package). */
export const fontFallbacks: Record<FontRole, string> = {
  display: "system-ui, sans-serif",
  body: "system-ui, -apple-system, sans-serif",
  editor: "Georgia, serif",
};

/**
 * Text styles of design language 1.0: size / line height in px, weight, tracking in em and the
 * face. `label` is uppercase (with `lang="tr"`, so "i" becomes "İ").
 */
export const textStyles = {
  display: { size: 40, lineHeight: 46, weight: 600, tracking: -0.02, font: "display" },
  page: { size: 32, lineHeight: 38, weight: 600, tracking: -0.02, font: "display" },
  section: { size: 20, lineHeight: 28, weight: 600, tracking: -0.01, font: "display" },
  item: { size: 16, lineHeight: 24, weight: 600, tracking: 0, font: "body" },
  body: { size: 15, lineHeight: 24, weight: 400, tracking: 0, font: "body" },
  small: { size: 14, lineHeight: 20, weight: 400, tracking: 0, font: "body" },
  meta: { size: 13, lineHeight: 20, weight: 500, tracking: 0, font: "body" },
  label: { size: 12, lineHeight: 16, weight: 600, tracking: 0.06, font: "body", uppercase: true },
} as const satisfies Record<
  string,
  {
    size: number;
    lineHeight: number;
    weight: number;
    tracking: number;
    font: FontRole;
    uppercase?: boolean;
  }
>;

export type TextStyleName = keyof typeof textStyles;

/**
 * Type scale for Tailwind `text-*`: `[fontSize, lineHeight]` in px. The design steps (same
 * values as {@link textStyles}) sit beside the older ones until T7.8.19.
 */
export const fontSize = {
  xs: [12, 16],
  sm: [14, 20],
  base: [16, 24],
  lg: [18, 28],
  xl: [20, 28],
  "2xl": [24, 32],
  "3xl": [30, 36],
  display: [40, 46],
  page: [32, 38],
  section: [20, 28],
  item: [16, 24],
  body: [15, 24],
  small: [14, 20],
  meta: [13, 20],
  label: [12, 16],
} as const satisfies Record<string, readonly [number, number]>;

export const fontWeight = {
  regular: "400",
  medium: "500",
  semibold: "600",
  bold: "700",
} as const;

/** Spacing scale in px, on a 4 px grid. Keys follow Tailwind (`p-4` = 16 px). */
export const spacing = {
  0: 0,
  0.5: 2,
  1: 4,
  1.5: 6,
  2: 8,
  3: 12,
  4: 16,
  5: 20,
  6: 24,
  8: 32,
  10: 40,
  12: 48,
  16: 64,
} as const satisfies Record<number, number>;

/** Corner radii in px (design language 1.0). */
export const radius = {
  none: 0,
  /** Chip, keyboard key. */
  xs: 8,
  /** Menu item, small button. */
  sm: 10,
  /** Button, input. */
  md: 12,
  /** Board card. */
  "card-sm": 14,
  /** Card. */
  lg: 16,
  /** Window, large card. */
  xl: 20,
  full: 999,
} as const;

/**
 * Responsive breakpoints in px (min widths), shared by `useBreakpoint` and Tailwind `md:` /
 * `lg:` / `xl:` (T0.4.6). Below `md` is a phone layout (bottom tabs); from `md` on, a sidebar.
 */
export const breakpoints = {
  md: 768,
  lg: 1024,
  xl: 1280,
} as const;

/** Fixed sizes of the app shell in px. */
export const layout = {
  /** Sidebar width from `md` on. */
  sidebarWidth: 248,
  /** Height of the wide top bar (T7.6.8); the sidebar title row matches it. */
  topBarHeight: 72,
  /** Height of the bottom tab bar, without the safe-area inset. */
  tabBarHeight: 56,
  /** Readable content width on wide screens. */
  contentMaxWidth: 1200,
  /** Default button height and touch target. */
  controlHeight: 44,
  /** Button height in dense lists. */
  controlHeightDense: 40,
  /** Narrower column for forms and settings on wide screens (T0.7.5). */
  formMaxWidth: 640,
} as const;
