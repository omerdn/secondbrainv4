/**
 * Where small layout preferences live on the web (a collapsed column, the last notebook):
 * `localStorage`. They are UI preferences, not cached data (ADR-0003).
 */
export const prefStorage = {
  /** Reads synchronously where the platform can (the web), so the first paint already uses it. */
  peek: (key: string): string | null => {
    try {
      return globalThis.localStorage?.getItem(`pref.${key}`) ?? null;
    } catch {
      return null;
    }
  },
  load: (key: string): Promise<string | null> => {
    try {
      return Promise.resolve(globalThis.localStorage?.getItem(`pref.${key}`) ?? null);
    } catch {
      return Promise.resolve(null);
    }
  },
  save: (key: string, value: string): Promise<void> => {
    try {
      globalThis.localStorage?.setItem(`pref.${key}`, value);
    } catch {
      // Private browsing or a full quota: the choice lasts for this visit only.
    }
    return Promise.resolve();
  },
};
