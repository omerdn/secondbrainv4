import * as SecureStore from "expo-secure-store";

/**
 * Where small layout preferences live on devices. The app already ships `expo-secure-store` for
 * the session token; this adds no native package (ADR-0026).
 */
export const prefStorage = {
  /** Secure store reads are asynchronous; devices wait for {@link prefStorage.load}. */
  peek: (): string | null => null,
  load: async (key: string): Promise<string | null> => {
    try {
      return await SecureStore.getItemAsync(`pref.${key}`);
    } catch {
      return null;
    }
  },
  save: async (key: string, value: string): Promise<void> => {
    try {
      await SecureStore.setItemAsync(`pref.${key}`, value);
    } catch {
      // Kept for this run only.
    }
  },
};
