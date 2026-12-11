import type { ColorScheme } from "@secondbrain/ui";

/** The person's theme choice on this device (PRD UX8, T7.6.16, T7.8.7). */
export type ThemePreference = "system" | "light" | "dark" | "auto";

/** In the order Settings shows them: Sistem, Gündüz, Akşam, Otomatik. */
export const THEME_PREFERENCES: readonly ThemePreference[] = ["system", "light", "dark", "auto"];

/** Storage key under `device-prefs`. */
export const THEME_PREF_KEY = "theme";

/** "Otomatik": Akşam from this hour, by the device's clock (UX8). */
export const EVENING_FROM = 19;
/** "Otomatik": Gündüz from this hour. */
export const DAY_FROM = 7;

/** A stored value, or the default ("system") when it is missing or unknown. */
export function parseThemePreference(raw: string | null | undefined): ThemePreference {
  return raw === "light" || raw === "dark" || raw === "auto" ? raw : "system";
}

/** The scheme "Otomatik" gives at `now`: Akşam 19:00–07:00, Gündüz otherwise (device time). */
export function scheduledScheme(now: Date): ColorScheme {
  const hour = now.getHours();
  return hour >= EVENING_FROM || hour < DAY_FROM ? "dark" : "light";
}

/** The next moment after `now` at which "Otomatik" switches (07:00 or 19:00, device time). */
export function nextSwitch(now: Date): Date {
  const at = (dayOffset: number, hour: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + dayOffset, hour, 0, 0, 0);
  const hour = now.getHours();
  if (hour < DAY_FROM) return at(0, DAY_FROM);
  if (hour < EVENING_FROM) return at(0, EVENING_FROM);
  return at(1, DAY_FROM);
}

/** The scheme to force on the theme provider; `undefined` follows the operating system. */
export function forcedScheme(preference: ThemePreference, now: Date): ColorScheme | undefined {
  if (preference === "system") return undefined;
  return preference === "auto" ? scheduledScheme(now) : preference;
}
