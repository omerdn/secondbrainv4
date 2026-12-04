import type { ReactNode } from "react";
import { View } from "react-native";

import { cx } from "../cx";

/**
 * Short fields side by side while they fit, stacked when they do not (PRD UX3). It wraps by width
 * alone, so it works inside a modal or a sheet of any size without measuring the screen.
 */
export function FieldRow({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <View className={cx("flex-row flex-wrap gap-3", className)}>
      {wrapEach(children, { flexGrow: 1, flexBasis: FIELD_MIN_WIDTH })}
    </View>
  );
}

/** Narrowest a field in a {@link FieldRow} gets before the row wraps. */
export const FIELD_MIN_WIDTH = 180;
/** Narrowest the main column of a {@link SplitLayout} gets before the aside drops below it. */
export const SPLIT_MAIN_MIN_WIDTH = 420;
/** Narrowest the aside of a {@link SplitLayout} gets. */
export const SPLIT_ASIDE_MIN_WIDTH = 260;

/**
 * Two regions of a detail or a form (PRD UX3, T7.6.7): the main content wide on the left, the meta
 * fields (dates, state, tags, progress) in a narrow column on the right. When the container is too
 * narrow for both, the aside drops below the main content; no breakpoint, so it follows the modal
 * or sheet it sits in.
 */
export function SplitLayout({ main, aside }: { main: ReactNode; aside?: ReactNode }) {
  if (aside === null || aside === undefined || aside === false) {
    return <View className="gap-4">{main}</View>;
  }
  return (
    <View className="flex-row flex-wrap items-start gap-4">
      <View
        className="gap-4"
        style={{ flexGrow: 2, flexShrink: 1, flexBasis: SPLIT_MAIN_MIN_WIDTH, minWidth: 0 }}
      >
        {main}
      </View>
      <View
        testID="split-aside"
        className="gap-4"
        style={{ flexGrow: 1, flexShrink: 1, flexBasis: SPLIT_ASIDE_MIN_WIDTH, minWidth: 0 }}
      >
        {aside}
      </View>
    </View>
  );
}

function wrapEach(children: ReactNode, style: { flexGrow: number; flexBasis: number }) {
  const list = Array.isArray(children) ? (children as ReactNode[]) : [children];
  return list
    .filter((child) => child !== null && child !== undefined && child !== false)
    .map((child, index) => (
      <View key={index} testID="field-row-slot" style={{ ...style, flexShrink: 1, minWidth: 0 }}>
        {child}
      </View>
    ));
}
