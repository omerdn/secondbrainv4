import { useId } from "react";
import { ScrollView, View } from "react-native";

import { cx } from "../cx";
import { pressState, webTransition } from "../interaction";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { Icon } from "./IconButton";
import { useMenu } from "./Menu";
import { Popover } from "./Popover";
import { StatePressable } from "./StatePressable";
import { Text } from "./Text";

/** Longer lists scroll, so the last choice stays reachable. */
const LIST_MAX_HEIGHT = 324;

export interface SelectOption<T extends string> {
  value: T;
  label: string;
}

export interface SelectProps<T extends string> {
  label: string;
  hideLabel?: boolean;
  options: readonly SelectOption<T>[];
  value: T | null;
  onChange: (next: T) => void;
  /** Shown while nothing is chosen. */
  placeholder?: string;
  disabled?: boolean;
  /** `field` (default): a 48 px field like an input. `chip`: the 36 px chip of form rows. */
  look?: "field" | "chip";
  className?: string;
}

/** A choice from a short list, in a popover list box (no native picker, same on every platform). */
export function Select<T extends string>({
  label,
  hideLabel = false,
  options,
  value,
  onChange,
  placeholder,
  disabled = false,
  look = "field",
  className,
}: SelectProps<T>) {
  const id = useId();
  const c = themes[useScheme()];
  const menu = useMenu();
  const chosen = options.find((o) => o.value === value);
  const chip = look === "chip";
  return (
    <View className={cx(className)} style={{ gap: 6 }}>
      {chip ? null : (
        <Text
          variant="small"
          weight={600}
          tone="strong"
          nativeID={`${id}-label`}
          className={cx(hideLabel && "absolute h-px w-px overflow-hidden opacity-0")}
        >
          {label}
        </Text>
      )}
      <View ref={menu.anchorRef} collapsable={false} className="self-stretch">
        <StatePressable
          accessibilityRole="combobox"
          accessibilityLabel={label}
          accessibilityState={{ expanded: menu.open, disabled }}
          aria-haspopup="listbox"
          aria-expanded={menu.open}
          disabled={disabled}
          onPress={menu.show}
          className={cx("flex-row items-center", chip && "self-start")}
          style={(state) => {
            const { hovered } = pressState(state);
            return {
              height: chip ? 36 : 48,
              gap: 8,
              paddingHorizontal: chip ? 12 : 14,
              borderRadius: chip ? 10 : 12,
              borderWidth: 1,
              borderColor: disabled ? c["segmented-bg"] : hovered ? c["border-hover"] : c.border,
              backgroundColor: disabled ? c.bg : hovered ? c["surface-hover"] : c.surface,
              ...webTransition(),
            };
          }}
        >
          <Text
            variant={chip ? "small" : "body"}
            weight={chip ? 600 : 400}
            tone={chosen === undefined ? "subtle" : disabled ? "subtle" : "default"}
            className={cx(!chip && "flex-1")}
            numberOfLines={1}
          >
            {chosen?.label ?? placeholder ?? ""}
          </Text>
          <Icon icon="expand" size={16} color={c["ink-muted"]} />
        </StatePressable>
      </View>
      <Popover
        visible={menu.open}
        onClose={menu.hide}
        anchorRef={menu.anchorRef}
        label={label}
        role="listbox"
      >
        <ScrollView style={{ maxHeight: LIST_MAX_HEIGHT }} keyboardShouldPersistTaps="handled">
          {options.map((option) => {
            const selected = option.value === value;
            return (
              <StatePressable
                key={option.value}
                role="option"
                aria-selected={selected}
                accessibilityState={{ selected }}
                accessibilityLabel={option.label}
                onPress={() => {
                  menu.hide();
                  onChange(option.value);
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
                    ...webTransition(),
                  };
                }}
              >
                <Text
                  variant="small"
                  weight={selected ? 600 : 400}
                  className="flex-1"
                  numberOfLines={1}
                >
                  {option.label}
                </Text>
                {selected ? <Icon icon="confirm" size={16} color={c.primary} /> : null}
              </StatePressable>
            );
          })}
        </ScrollView>
      </Popover>
    </View>
  );
}
