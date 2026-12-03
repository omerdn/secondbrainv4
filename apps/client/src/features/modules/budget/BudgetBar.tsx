import { View } from "react-native";

import { spentShare } from "./model";

/** Spending against a limit; red once past it (K2). */
export function BudgetBar({
  spent,
  limit,
  over,
}: {
  spent: string | null;
  limit: string;
  over: boolean;
}) {
  const share = spentShare(spent, limit);
  return (
    <View
      accessibilityRole="progressbar"
      accessibilityValue={{ min: 0, max: 100, now: Math.round(share * 100) }}
      className="h-2 overflow-hidden rounded-full bg-border"
    >
      <View
        className={over ? "h-full bg-danger" : "h-full bg-primary"}
        style={{ width: `${share * 100}%` }}
      />
    </View>
  );
}
