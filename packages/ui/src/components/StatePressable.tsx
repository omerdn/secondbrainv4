import { type ComponentRef, type Ref, useState } from "react";
import type { View } from "react-native";
import {
  type GestureResponderEvent,
  type MouseEvent,
  Pressable,
  type PressableProps,
  type StyleProp,
  type ViewStyle,
} from "react-native";

import type { PressState } from "../interaction";

export interface StatePressableProps extends Omit<PressableProps, "style" | "children"> {
  /** Drawn from the current state; a plain object reaches the view even with `className`. */
  style?: StyleProp<ViewStyle> | ((state: PressState) => StyleProp<ViewStyle>);
  /**
   * Like a function `style`, under a name wrappers leave alone: expo-router's `Link asChild`
   * merges `style` into an array, which would drop a function.
   */
  stateStyle?: (state: PressState) => StyleProp<ViewStyle>;
  children?: React.ReactNode | ((state: PressState) => React.ReactNode);
  className?: string;
  ref?: Ref<ComponentRef<typeof View>> | undefined;
}

/**
 * A `Pressable` whose style follows hover and press. NativeWind drops a function `style` on a
 * view that also has a `className`, so this tracks the state itself and passes a plain style.
 */
export function StatePressable({
  style,
  stateStyle,
  children,
  onHoverIn,
  onHoverOut,
  onPressIn,
  onPressOut,
  ...rest
}: StatePressableProps) {
  const [hovered, setHovered] = useState(false);
  const [pressed, setPressed] = useState(false);
  const state: PressState = { hovered: hovered && rest.disabled !== true, pressed };
  return (
    <Pressable
      {...rest}
      onHoverIn={(e: MouseEvent) => {
        setHovered(true);
        onHoverIn?.(e);
      }}
      onHoverOut={(e: MouseEvent) => {
        setHovered(false);
        onHoverOut?.(e);
      }}
      onPressIn={(e: GestureResponderEvent) => {
        setPressed(true);
        onPressIn?.(e);
      }}
      onPressOut={(e: GestureResponderEvent) => {
        setPressed(false);
        onPressOut?.(e);
      }}
      style={[typeof style === "function" ? style(state) : style, stateStyle?.(state)]}
    >
      {typeof children === "function" ? children(state) : children}
    </Pressable>
  );
}
