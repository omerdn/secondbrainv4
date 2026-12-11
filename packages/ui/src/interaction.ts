import { Platform, type PressableStateCallbackType, type ViewStyle } from "react-native";

/** The states a pressable is drawn in (design: default, hover, pressed, focus, disabled). */
export interface PressState {
  pressed: boolean;
  /** Pointer over it; web and pointer devices only. Looks only, never behaviour (ADR-0012). */
  hovered: boolean;
}

/** Reads React Native's pressable state; `hovered` comes from react-native-web. */
export function pressState(state: PressableStateCallbackType): PressState {
  return { pressed: state.pressed, hovered: (state as { hovered?: boolean }).hovered === true };
}

/**
 * State changes fade in 150 ms ease-out on the web (design rule); native redraws at once.
 * Keyboard focus draws the global `:focus-visible` ring (global.css); `focusColor` recolors it.
 */
export function webTransition(focusColor?: string): ViewStyle {
  if (Platform.OS !== "web") return {};
  return {
    transitionProperty: "background-color, border-color, color, box-shadow, transform, opacity",
    transitionDuration: "150ms",
    transitionTimingFunction: "cubic-bezier(.2, .8, .2, 1)",
    ...(focusColor === undefined ? {} : { outlineColor: focusColor }),
  } as ViewStyle;
}
