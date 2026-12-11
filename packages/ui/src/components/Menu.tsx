import { type ComponentRef, type ReactNode, useRef, useState } from "react";
import { View } from "react-native";

import { pressState, webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { type Measurable, Popover } from "./Popover";
import { StatePressable } from "./StatePressable";
import { Text } from "./Text";

export type MenuEntry =
  | {
      label: string;
      onPress: () => void;
      /** A shortcut shown at the end, e.g. "↵" or "⌫". */
      shortcut?: string;
      /** Dangerous and irreversible-looking: red text ("Çöpe at"). */
      danger?: boolean;
      disabled?: boolean;
      icon?: ReactNode;
    }
  | "separator";

export interface MenuProps {
  visible: boolean;
  onClose: () => void;
  anchorRef: React.RefObject<Measurable | null>;
  /** Accessible name, e.g. "Kart seçenekleri". */
  label: string;
  entries: readonly MenuEntry[];
  width?: number;
}

/**
 * A context menu: from a card's "…" (or a right click on the web). Items are 36 px; choosing
 * one closes the menu and then runs it.
 */
export function Menu({ visible, onClose, anchorRef, label, entries, width = 240 }: MenuProps) {
  const c = themes[useScheme()];
  return (
    <Popover visible={visible} onClose={onClose} anchorRef={anchorRef} label={label} width={width}>
      {entries.map((entry, i) =>
        entry === "separator" ? (
          <View
            key={`sep-${i}`}
            aria-hidden
            style={{
              height: 1,
              backgroundColor: c.divider,
              marginVertical: 4,
              marginHorizontal: 6,
            }}
          />
        ) : (
          <StatePressable
            key={entry.label}
            role="menuitem"
            accessibilityRole="menuitem"
            accessibilityLabel={entry.label}
            accessibilityState={{ disabled: entry.disabled === true }}
            disabled={entry.disabled}
            onPress={() => {
              onClose();
              entry.onPress();
            }}
            className="flex-row items-center"
            style={(state) => {
              const { hovered, pressed } = pressState(state);
              return {
                height: 36,
                gap: 8,
                paddingHorizontal: 10,
                borderRadius: 8,
                backgroundColor: pressed
                  ? c["surface-pressed"]
                  : hovered
                    ? c["surface-2"]
                    : "transparent",
                opacity: entry.disabled === true ? 0.5 : 1,
                ...webTransition(),
              };
            }}
          >
            {entry.icon}
            <Text
              variant="small"
              weight={entry.danger === true ? 600 : 400}
              tone={entry.danger === true ? "danger" : "default"}
              className="flex-1"
              numberOfLines={1}
            >
              {entry.label}
            </Text>
            {entry.shortcut !== undefined ? (
              <Text
                variant="eyebrow"
                tone={entry.danger === true ? "danger" : "muted"}
                style={{ textTransform: "none", letterSpacing: 0 }}
                weight={400}
              >
                {entry.shortcut}
              </Text>
            ) : null}
          </StatePressable>
        ),
      )}
    </Popover>
  );
}

/** Open/close state and the anchor ref for a {@link Menu} or {@link Popover}. */
export function useMenu<T extends Measurable = ComponentRef<typeof View>>() {
  const anchorRef = useRef<T | null>(null);
  const [open, setOpen] = useState(false);
  return {
    anchorRef,
    open,
    show: () => setOpen(true),
    hide: () => setOpen(false),
  };
}
