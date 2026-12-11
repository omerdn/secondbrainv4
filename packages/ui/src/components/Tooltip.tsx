import { type ReactNode, useEffect, useRef, useState } from "react";
import { Pressable, View } from "react-native";

import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { Text } from "./Text";

/** Hover delay before a tooltip shows (design: 400 ms). */
export const TOOLTIP_DELAY_MS = 400;

export interface TooltipBubbleProps {
  label: string;
  /** A keyboard shortcut after the label, e.g. "T". */
  shortcut?: string;
  testID?: string;
}

/** The dark bubble with its arrow, centred under its anchor. Decorative: the anchor has the name. */
export function TooltipBubble({ label, shortcut, testID = "tooltip" }: TooltipBubbleProps) {
  const c = themes[useScheme()];
  return (
    <View
      pointerEvents="none"
      testID={testID}
      role="tooltip"
      className="absolute left-1/2 top-full z-50 items-center"
      style={{ transform: [{ translateX: "-50%" }], marginTop: 6 }}
    >
      <View
        aria-hidden
        style={{
          width: 0,
          height: 0,
          borderLeftWidth: 6,
          borderRightWidth: 6,
          borderBottomWidth: 6,
          borderLeftColor: "transparent",
          borderRightColor: "transparent",
          borderBottomColor: c.inverse,
        }}
      />
      <View
        className="flex-row items-center"
        style={{
          gap: 8,
          backgroundColor: c.inverse,
          borderRadius: 8,
          paddingVertical: 6,
          paddingHorizontal: 10,
        }}
      >
        <Text
          variant="meta"
          weight={600}
          tone="inherit"
          numberOfLines={1}
          style={{ color: c["on-inverse"] }}
        >
          {label}
        </Text>
        {shortcut !== undefined ? (
          <Text
            variant="eyebrow"
            weight={400}
            tone="inherit"
            style={{ color: c["on-inverse-muted"], textTransform: "none", letterSpacing: 0 }}
          >
            {shortcut}
          </Text>
        ) : null}
      </View>
    </View>
  );
}

/** True `delay` ms after `hovered` turns on; off at once when it turns off. */
export function useHoverIntent(hovered: boolean, delay = TOOLTIP_DELAY_MS): boolean {
  const [shown, setShown] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    if (!hovered) {
      setShown(false);
      return;
    }
    timer.current = setTimeout(() => setShown(true), delay);
    return () => {
      if (timer.current !== null) clearTimeout(timer.current);
    };
  }, [hovered, delay]);
  return shown;
}

export interface TooltipProps extends TooltipBubbleProps {
  children: ReactNode;
}

/**
 * Shows {@link TooltipBubble} after resting the pointer 400 ms on `children`. Only for icon
 * buttons, whose accessible name already says the same: nothing depends on it (ADR-0012).
 * `IconButton` has it built in; this is for other icon-only controls.
 */
export function Tooltip({ label, shortcut, children }: TooltipProps) {
  const [hovered, setHovered] = useState(false);
  const shown = useHoverIntent(hovered);
  return (
    <Pressable
      accessible={false}
      focusable={false}
      onHoverIn={() => setHovered(true)}
      onHoverOut={() => setHovered(false)}
      className="relative self-start"
    >
      {children}
      {shown ? (
        <TooltipBubble label={label} {...(shortcut === undefined ? {} : { shortcut })} />
      ) : null}
    </Pressable>
  );
}
