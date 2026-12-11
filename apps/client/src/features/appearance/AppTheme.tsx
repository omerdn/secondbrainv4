import { ThemeProvider, useDesignFonts } from "@secondbrain/ui";
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import { AppState, Platform } from "react-native";

import { prefStorage } from "@/lib/device-prefs";

import {
  forcedScheme,
  nextSwitch,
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
 * device; "system" follows the operating system. Modals pick it up through `ThemeScope`. It
 * also loads the design faces (T7.8.2).
 */
export function AppTheme({
  children,
  clock = () => new Date(),
}: {
  children: ReactNode;
  /** The device clock "Otomatik" reads; injected in tests. */
  clock?: () => Date;
}) {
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
  const now = useAutoClock(preference === "auto", clock);
  const choose = useCallback((next: ThemePreference) => {
    setPreference(next);
    void prefStorage.save(THEME_PREF_KEY, next);
  }, []);
  // Native text in a face that has not loaded yet errors; the web swaps the face in (ADR-0031).
  const fontsReady = useDesignFonts() || Platform.OS === "web";
  return (
    <ThemePreferenceContext.Provider value={[preference, choose] as const}>
      <ThemeProvider scheme={forcedScheme(preference, now)}>
        {fontsReady ? children : null}
      </ThemeProvider>
    </ThemePreferenceContext.Provider>
  );
}

/**
 * The time "Otomatik" is drawn for (UX8): re-read at the next 07:00 / 19:00 while the app is
 * open, and whenever it comes back to the foreground (timers may not run in the background).
 */
function useAutoClock(active: boolean, clock: () => Date): Date {
  const [now, setNow] = useState(clock);
  const read = useRef(clock);
  read.current = clock;
  useEffect(() => {
    if (!active) return undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const schedule = () => {
      const current = read.current();
      setNow(current);
      if (timer !== undefined) clearTimeout(timer);
      // A second past the boundary, so the hour read then is already the new one.
      const wait = nextSwitch(current).getTime() - current.getTime() + 1000;
      timer = setTimeout(schedule, wait);
    };
    schedule();
    const subscription = AppState.addEventListener("change", (state) => {
      if (state === "active") schedule();
    });
    return () => {
      if (timer !== undefined) clearTimeout(timer);
      subscription.remove();
    };
  }, [active]);
  return now;
}
