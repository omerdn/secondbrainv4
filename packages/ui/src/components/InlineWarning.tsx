import { useCallback, useEffect, useRef, useState } from "react";
import { Animated, View } from "react-native";

import { duration, easing, useReducedMotion } from "../motion";
import { Icon } from "./IconButton";
import { Text } from "./Text";

/** How long a contextual warning stays after the attempt that raised it (transitions.dev hold). */
export const WARNING_HOLD_MS = 3000;

/**
 * Raise a contextual warning (PRD UX2): `flag()` on a rule-breaking attempt shows it, it hides
 * itself after {@link WARNING_HOLD_MS}, and `dismiss()` hides it at once (the rule is satisfied).
 */
export function useViolation(holdMs = WARNING_HOLD_MS) {
  const [shown, setShown] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const clear = () => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  };
  useEffect(() => clear, []);
  const flag = useCallback(() => {
    clear();
    setShown(true);
    timer.current = setTimeout(() => {
      setShown(false);
    }, holdMs);
  }, [holdMs]);
  const dismiss = useCallback(() => {
    clear();
    setShown(false);
  }, []);
  return { shown, flag, dismiss };
}

/**
 * A non-critical rule hint shown next to the field only while the rule is being broken (PRD UX2).
 * Enters with a short rise and a small shake (transitions.dev "error state shake"); announced to
 * screen readers as a polite live region. Critical warnings do not use this: they stay visible.
 */
export function InlineWarning({ visible, message }: { visible: boolean; message: string }) {
  const reduced = useReducedMotion();
  const progress = useRef(new Animated.Value(visible ? 1 : 0)).current;
  const shake = useRef(new Animated.Value(0)).current;
  const [mounted, setMounted] = useState(visible);
  useEffect(() => {
    if (visible) setMounted(true);
    if (reduced) {
      progress.setValue(visible ? 1 : 0);
      if (!visible) setMounted(false);
      return;
    }
    const enter = Animated.timing(progress, {
      toValue: visible ? 1 : 0,
      duration: visible ? duration.fast : duration.quick,
      easing: easing.smoothOut,
      useNativeDriver: false,
    });
    if (visible) {
      shake.setValue(0);
      Animated.parallel([
        enter,
        Animated.sequence([
          Animated.timing(shake, { toValue: 1, duration: duration.micro, useNativeDriver: false }),
          Animated.timing(shake, { toValue: -1, duration: duration.micro, useNativeDriver: false }),
          Animated.timing(shake, { toValue: 0, duration: duration.micro, useNativeDriver: false }),
        ]),
      ]).start();
    } else {
      enter.start(({ finished }) => {
        if (finished) setMounted(false);
      });
    }
  }, [visible, reduced, progress, shake]);
  if (!mounted) return null;
  return (
    <Animated.View
      accessibilityLiveRegion="polite"
      aria-live="polite"
      style={{
        opacity: progress,
        transform: [
          { translateY: progress.interpolate({ inputRange: [0, 1], outputRange: [-4, 0] }) },
          { translateX: shake.interpolate({ inputRange: [-1, 1], outputRange: [-3, 3] }) },
        ],
      }}
    >
      <View
        testID="inline-warning"
        className="flex-row items-center gap-1.5 rounded-md bg-warning/15 px-2 py-1"
      >
        <Icon icon="warning" size={14} tone="warning" />
        <Text variant="caption">{message}</Text>
      </View>
    </Animated.View>
  );
}
