import { type ReactNode, type RefObject, useEffect, useState } from "react";
import { Modal, Pressable, StyleSheet, useWindowDimensions, View } from "react-native";

import { useEffects } from "../effects";
import { ThemeScope, useScheme } from "../ThemeProvider";
import { themes } from "../tokens";

/** Something that can report where it is on screen (a View or Pressable ref). */
export interface Measurable {
  measureInWindow(callback: (x: number, y: number, width: number, height: number) => void): void;
}

export interface Anchor {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * Where a floating surface of `size` goes under `anchor` (4 px gap), kept inside the window:
 * flipped above when it would run off the bottom, pushed left when off the right. Pure.
 */
export function placeBelow(
  anchor: Anchor,
  size: { width: number; height: number },
  window: { width: number; height: number },
  margin = 8,
): { left: number; top: number } {
  const below = anchor.y + anchor.height + 4;
  const top =
    below + size.height + margin > window.height
      ? Math.max(margin, anchor.y - size.height - 4)
      : below;
  const left = Math.min(Math.max(margin, anchor.x), window.width - size.width - margin);
  return { left: Math.max(margin, left), top };
}

export interface PopoverProps {
  visible: boolean;
  onClose: () => void;
  anchorRef: RefObject<Measurable | null>;
  /** Accessible name of the surface. */
  label: string;
  role?: "menu" | "listbox" | "dialog";
  width?: number;
  children: ReactNode;
}

/**
 * A floating surface next to its trigger ("Yüzen": 12/32 shadow, no border), on React
 * Native's `Modal`, so it works on every platform (ADR-0012). Esc, back and a tap outside close
 * it.
 */
export function Popover({
  visible,
  onClose,
  anchorRef,
  label,
  role = "menu",
  width = 240,
  children,
}: PopoverProps) {
  const window = useWindowDimensions();
  const c = themes[useScheme()];
  const fx = useEffects();
  const [anchor, setAnchor] = useState<Anchor | null>(null);
  const [height, setHeight] = useState(0);
  useEffect(() => {
    if (!visible) return;
    anchorRef.current?.measureInWindow((x, y, w, h) => setAnchor({ x, y, width: w, height: h }));
  }, [visible, anchorRef]);
  const place =
    anchor === null ? { left: -9999, top: -9999 } : placeBelow(anchor, { width, height }, window);
  return (
    <Modal visible={visible} transparent animationType="none" onRequestClose={onClose}>
      <ThemeScope>
        <Pressable
          testID="popover-backdrop"
          accessible={false}
          focusable={false}
          onPress={onClose}
          style={StyleSheet.absoluteFill}
        />
        <View
          // "listbox" is a valid ARIA role that React Native's `Role` type lacks.
          {...({ role } as object)}
          aria-label={label}
          onLayout={(e) => setHeight(e.nativeEvent.layout.height)}
          style={{
            position: "absolute",
            left: place.left,
            top: place.top,
            width,
            padding: 6,
            borderRadius: 14,
            backgroundColor: c.surface,
            boxShadow: fx.shadowPopover,
          }}
        >
          {children}
        </View>
      </ThemeScope>
    </Modal>
  );
}
