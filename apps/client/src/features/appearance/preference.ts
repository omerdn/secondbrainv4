import type { ColorScheme } from "@secondbrain/ui";

/** The person's theme choice on this device (PRD UX8, T7.6.16). */
export type ThemePreference = "system" | "light" | "dark";

export const THEME_PREFERENCES: readonly ThemePreference[] = ["system", "light", "dark"];

/** Storage key under `device-prefs`. */
export const THEME_PREF_KEY = "theme";

/** A stored value, or the default ("system") when it is missing or unknown. */
export function parseThemePreference(raw: string | null | undefined): ThemePreference {
  return raw === "light" || raw === "dark" ? raw : "system";
}

/** The scheme to force on the theme provider; `undefined` follows the operating system. */
export function forcedScheme(preference: ThemePreference): ColorScheme | undefined {
  return preference === "system" ? undefined : preference;
}
