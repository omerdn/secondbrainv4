import { useScheme } from "./ThemeProvider";
import { type Effects, effects } from "./tokens";

/**
 * Shadows, overlays and focus rings of the current scheme (ADR-0031), as `boxShadow` /
 * `backgroundColor` style values; React Native draws `boxShadow` on every platform.
 */
export function useEffects(): Effects {
  return effects[useScheme()];
}
