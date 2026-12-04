import { ThemeProvider } from "@secondbrain/ui";
import { createContext, type ReactNode, useCallback, useContext, useEffect, useState } from "react";

import { prefStorage } from "@/lib/device-prefs";

import {
  forcedScheme,
  parseThemePreference,
  THEME_PREF_KEY,
  type ThemePreference,
} from "./preference";

type ThemePreferenceValue = readonly [ThemePreference, (next: ThemePreference) => void];

const ThemePreferenceContext = createContext<ThemePreferenceValue>(["system", () => undefined]);

/** The theme choice and its setter, from the nearest {@link AppTheme}. */
export function useThemePreference(): ThemePreferenceValue {
  return useContext(ThemePreferenceContext);
}

/**
 * The root theme (PRD UX8, T7.6.16): applies the scheme chosen in Settings, remembered on this
 * device; "system" follows the operating system. Modals pick it up through `ThemeScope`.
 */
export function AppTheme({ children }: { children: ReactNode }) {
  // The web reads it synchronously, so the first paint is already in the chosen theme.
  const [preference, setPreference] = useState(() =>
    parseThemePreference(prefStorage.peek(THEME_PREF_KEY)),
  );
  useEffect(() => {
    let alive = true;
    void prefStorage.load(THEME_PREF_KEY).then((raw) => {
      if (alive && raw !== null) setPreference(parseThemePreference(raw));
    });
    return () => {
      alive = false;
    };
  }, []);
  const choose = useCallback((next: ThemePreference) => {
    setPreference(next);
    void prefStorage.save(THEME_PREF_KEY, next);
  }, []);
  return (
    <ThemePreferenceContext.Provider value={[preference, choose] as const}>
      <ThemeProvider scheme={forcedScheme(preference)}>{children}</ThemeProvider>
    </ThemePreferenceContext.Provider>
  );
}
