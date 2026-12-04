import { useEffect, useState } from "react";
import { AccessibilityInfo, Easing } from "react-native";

/**
 * Motion tokens (PRD UX7, ADR-0028), translated from the transitions.dev root tokens: the same
 * durations and curves, applied with React Native animation instead of CSS (ADR-0012).
 */
export const duration = {
  stagger: 40,
  micro: 80,
  quick: 150,
  fast: 250,
  medium: 350,
  slow: 400,
  verySlow: 500,
} as const;

export const easing = {
  /** Open and close of modals, dropdowns and panels; position changes. */
  smoothOut: Easing.bezier(0.22, 1, 0.36, 1),
  inOut: Easing.bezier(0.42, 0, 0.58, 1),
  out: Easing.bezier(0, 0, 0.58, 1),
  /** Small pop (badge, chip). */
  bounce: Easing.bezier(0.34, 1.36, 0.64, 1),
} as const;

/** True while the system asks for reduced motion; animations then jump to their end state. */
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(false);
  useEffect(() => {
    let alive = true;
    void AccessibilityInfo.isReduceMotionEnabled().then((value) => {
      if (alive) setReduced(value);
    });
    const subscription = AccessibilityInfo.addEventListener("reduceMotionChanged", setReduced);
    return () => {
      alive = false;
      subscription.remove();
    };
  }, []);
  return reduced;
}
