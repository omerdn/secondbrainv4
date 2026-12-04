import * as SecureStore from "expo-secure-store";

/**
 * Where the top strip's choice is kept on devices (PRD E7), per user. The app already ships
 * `expo-secure-store` for the session token; this adds no native package (ADR-0026).
 */
const key = (userId: string) => `tag-filter.${userId}`;

export const selectionStorage = {
  load: async (userId: string): Promise<string | null> => {
    try {
      return await SecureStore.getItemAsync(key(userId));
    } catch {
      return null;
    }
  },
  save: async (userId: string, value: string): Promise<void> => {
    try {
      await SecureStore.setItemAsync(key(userId), value);
    } catch {
      // Kept for this run only.
    }
  },
};
