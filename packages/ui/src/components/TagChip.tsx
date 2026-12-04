import { Pressable, Text, View } from "react-native";

import { cx } from "../cx";
import { TeamScope } from "../ThemeProvider";

export interface TagChipProps {
  label: string;
  /**
   * Team tag: the team's color. Team tags use the team color and a distinct filled style, so
   * they stand apart from personal tags without separate lists (PRD E3). Omit for personal tags.
   */
  teamColor?: string | null;
  /** Personal tag: the color its owner chose, drawn as a dot before the label. Ignored for team tags. */
  color?: string | null;
  /** Selected state, e.g. in a filter bar. */
  selected?: boolean;
  onPress?: () => void;
  /** Shows a remove button. */
  onRemove?: () => void;
  /** Accessibility label of the remove button (localised by the caller, T0.4.7). */
  removeLabel?: string;
  /** Accessibility label of the chip when `label` alone is ambiguous; defaults to `label`. */
  accessibilityLabel?: string;
}

/** Smallest press target of a chip, in px (WCAG 2.5.8). */
const MIN_TARGET = 24;

/** Tag label; personal tags are outlined, team tags are filled with the team color. */
export function TagChip({
  label,
  teamColor,
  color,
  selected = false,
  onPress,
  onRemove,
  removeLabel = `Remove ${label}`,
  accessibilityLabel = label,
}: TagChipProps) {
  const team = teamColor !== undefined && teamColor !== null;
  const chip = (
    <View
      className={cx(
        "flex-row items-center self-start rounded-full",
        team ? "bg-team" : "border bg-surface",
        !team && (selected ? "border-primary" : "border-border"),
        team && selected && "border-2 border-foreground",
      )}
    >
      <Pressable
        // The whole chip is the target, at least 24 px tall (WCAG 2.5.8); web has no hitSlop.
        className="flex-row items-center gap-1 px-2 py-0.5"
        style={onPress !== undefined ? { minHeight: MIN_TARGET } : undefined}
        disabled={onPress === undefined}
        onPress={onPress}
        accessibilityRole={onPress !== undefined ? "button" : "text"}
        accessibilityState={{ selected }}
        accessibilityLabel={accessibilityLabel}
      >
        {!team && color !== undefined && color !== null ? (
          <View
            testID="tag-dot"
            className="h-2 w-2 rounded-full"
            style={{ backgroundColor: color }}
          />
        ) : null}
        <Text
          className={cx(
            "text-xs",
            team ? "font-semibold text-team-foreground" : "font-medium text-foreground",
          )}
        >
          {team ? `# ${label}` : label}
        </Text>
      </Pressable>
      {onRemove !== undefined ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={removeLabel}
          hitSlop={8}
          onPress={onRemove}
          className="-ml-1 justify-center pr-2"
          style={{ minHeight: MIN_TARGET, minWidth: MIN_TARGET / 2 }}
        >
          <Text className={cx("text-xs", team ? "text-team-foreground" : "text-muted")}>✕</Text>
        </Pressable>
      ) : null}
    </View>
  );
  return team ? <TeamScope color={teamColor}>{chip}</TeamScope> : chip;
}
