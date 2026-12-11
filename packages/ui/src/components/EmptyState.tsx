import type { ReactNode } from "react";
import { View } from "react-native";

import { cx } from "../cx";
import { useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { Button } from "./Button";
import { Text } from "./Text";

export interface EmptyStateProps {
  /** The state, in bold: "Bu defter henüz boş". */
  title: string;
  /** Why it is empty, or what to do next. */
  description?: string;
  /** A calm icon; drawn on a 48 px tile. */
  icon?: ReactNode;
  /** `primary`: a green tile, for a fresh start. `neutral` (default): a quiet tile. */
  tone?: "primary" | "neutral";
  /** The single next step. */
  action?: { title: string; onPress: () => void; variant?: "primary" | "secondary" };
  /** Draws the card around it (as on a page of its own). */
  framed?: boolean;
  className?: string;
}

/**
 * An empty area is a start (design principle 4): always in this order, icon, state, reason or
 * suggestion, one action.
 */
export function EmptyState({
  title,
  description,
  icon,
  tone = "neutral",
  action,
  framed = false,
  className,
}: EmptyStateProps) {
  const c = themes[useScheme()];
  return (
    <View
      className={cx("items-center px-6 py-8", className)}
      style={[
        { gap: 10 },
        framed
          ? { borderRadius: 20, borderWidth: 1, borderColor: c.border, backgroundColor: c.surface }
          : null,
      ]}
    >
      {icon !== undefined ? (
        <View
          testID="empty-state-icon"
          className="items-center justify-center"
          style={{
            width: 48,
            height: 48,
            borderRadius: 14,
            backgroundColor: tone === "primary" ? c["primary-soft"] : c["surface-2"],
          }}
        >
          {icon}
        </View>
      ) : null}
      <Text variant="item" weight={700} accessibilityRole="header" className="text-center">
        {title}
      </Text>
      {description !== undefined ? (
        <Text variant="small" tone="muted" className="max-w-sm text-center">
          {description}
        </Text>
      ) : null}
      {action !== undefined ? (
        <Button
          title={action.title}
          onPress={action.onPress}
          variant={action.variant ?? "primary"}
          size="dense"
          className="mt-1.5"
        />
      ) : null}
    </View>
  );
}
