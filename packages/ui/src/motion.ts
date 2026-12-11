import { useEffect, useRef, useState } from "react";
import { AccessibilityInfo, Animated, Easing, type EasingFunction } from "react-native";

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

/**
 * Motion of design language 1.0 (ADR-0031, `--dur-*` and `--ease-out` in the hand-off package):
 * state changes 150 ms (`fast`) or 200 ms (`base`), page changes 240 ms, one ease-out curve.
 * The older tokens above give way to these as screens move to the design (T7.8.19).
 */
export const motion = {
  fast: 150,
  base: 200,
  page: 240,
  easeOut: Easing.bezier(0.2, 0.8, 0.2, 1),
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

/**
 * Moves `value` to `toValue` with the motion tokens (default: `duration.fast`, `easing.smoothOut`)
 * and calls `onEnd` when it gets there. With reduced motion it jumps there at once (UX7). Every
 * animation of the app goes through here or {@link useEntrance}, so timing lives in one place.
 */
export function animateTo(
  value: Animated.Value,
  toValue: number,
  {
    reduced,
    ms = duration.fast,
    curve = easing.smoothOut,
    onEnd,
  }: { reduced: boolean; ms?: number; curve?: EasingFunction; onEnd?: () => void },
): void {
  if (reduced) {
    value.setValue(toValue);
    onEnd?.();
    return;
  }
  Animated.timing(value, {
    toValue,
    duration: ms,
    easing: curve,
    // Web has no native driver; the same code runs on every platform.
    useNativeDriver: false,
  }).start(({ finished }) => {
    if (finished) onEnd?.();
  });
}

/**
 * 0 → 1 each time `visible` turns on: the entrance of a modal, sheet, menu or panel
 * (transitions.dev modal and dropdown). Off, it is 0 at once, as the surface unmounts. `ms`
 * opts into the design motion (`motion.*` and its curve).
 */
export function useEntrance(visible: boolean, ms?: number): Animated.Value {
  const reduced = useReducedMotion();
  const progress = useRef(new Animated.Value(visible && reduced ? 1 : 0)).current;
  useEffect(() => {
    if (!visible) {
      progress.setValue(0);
      return;
    }
    progress.setValue(reduced ? 1 : 0);
    // A duration given means a design-language surface: its 150/200/240 ms and ease-out curve.
    animateTo(progress, 1, ms === undefined ? { reduced } : { reduced, ms, curve: motion.easeOut });
  }, [visible, reduced, progress, ms]);
  return progress;
}
