/**
 * Where the top strip's choice is kept on the web (PRD E7): `localStorage`, per user. It is a
 * UI preference, not cached data (ADR-0003, ADR-0027).
 */
const key = (userId: string) => `tag-filter.${userId}`;

export const selectionStorage = {
  load: (userId: string): Promise<string | null> => {
    try {
      return Promise.resolve(globalThis.localStorage?.getItem(key(userId)) ?? null);
    } catch {
      return Promise.resolve(null);
    }
  },
  save: (userId: string, value: string): Promise<void> => {
    try {
      globalThis.localStorage?.setItem(key(userId), value);
    } catch {
      // Private browsing or a full quota: the choice lasts for this visit only.
    }
    return Promise.resolve();
  },
};
