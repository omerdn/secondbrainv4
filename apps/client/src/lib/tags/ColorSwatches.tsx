import { StatePressable, themes, useScheme, webTransition } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { colorName } from "./colors";

/**
 * One color out of a fixed set, as round swatches (tags, teams, board columns). Each is named in
 * words for screen readers; the chosen one has a ring around it.
 */
export function ColorSwatches({
  label,
  colors,
  value,
  onChange,
  allowNone = false,
  disabled = false,
}: {
  label: string;
  colors: readonly string[];
  value: string | null;
  onChange: (color: string | null) => void;
  /** Adds "no color" in front. */
  allowNone?: boolean;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const options = allowNone ? [null, ...colors] : colors;
  return (
    <View
      className="flex-row flex-wrap items-center"
      style={{ gap: 4 }}
      accessibilityRole="radiogroup"
      accessibilityLabel={label}
    >
      {options.map((color) => {
        const selected = value === color;
        return (
          <StatePressable
            key={color ?? "none"}
            accessibilityRole="radio"
            accessibilityLabel={color === null ? t("tags.noColor") : colorName(color, t)}
            accessibilityState={{ selected, checked: selected }}
            disabled={disabled}
            onPress={() => {
              onChange(color);
            }}
            className="items-center justify-center"
            style={({ hovered }) => ({
              width: 34,
              height: 34,
              borderRadius: 17,
              borderWidth: 2,
              borderColor: selected ? c.ink : hovered ? c["border-hover"] : "transparent",
              ...webTransition(),
            })}
          >
            <View
              className="items-center justify-center overflow-hidden"
              style={{
                width: 24,
                height: 24,
                borderRadius: 12,
                backgroundColor: color ?? c.surface,
                borderWidth: color === null ? 1 : 0,
                borderColor: c["border-strong"],
              }}
            >
              {color === null ? (
                // The usual "none": a line across.
                <View
                  style={{
                    width: 24,
                    height: 1.5,
                    backgroundColor: c["border-hover"],
                    transform: [{ rotate: "-45deg" }],
                  }}
                />
              ) : null}
            </View>
          </StatePressable>
        );
      })}
    </View>
  );
}
