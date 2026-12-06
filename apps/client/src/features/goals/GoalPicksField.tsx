import { useApi } from "@secondbrain/api-client/react";
import { cx, Input, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { linkCandidates, type PickedItem, pickFilter, type PickKind } from "./model";

/**
 * Searches the items of one kind a new goal may take and lets them be chosen (D8, T7.7.25): only
 * the caller's unshared items for a personal goal, the team's for a team goal. No hover: rows are
 * pressed (ADR-0012).
 */
export function GoalPicksField({
  kind,
  teamId,
  value,
  onToggle,
}: {
  kind: PickKind;
  teamId: string | null;
  value: readonly PickedItem[];
  onToggle: (item: PickedItem) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [query, setQuery] = useState("");
  const items = useQuery({
    queryKey: ["items", "filter", "goal-picks", kind, teamId],
    queryFn: () => api.items.filter(pickFilter(kind, teamId), { limit: 200 }),
  });
  const all = items.isSuccess ? linkCandidates(items.data.items, [], "") : [];
  const shown = items.isSuccess ? linkCandidates(items.data.items, [], query) : [];
  return (
    <View className="gap-2">
      <Text tone="muted">{t(`goals.pickHint.${teamId === null ? "personal" : "team"}`)}</Text>
      {items.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : items.isError ? (
        <Text tone="danger">{t("goals.pickFailed")}</Text>
      ) : all.length === 0 ? (
        <Text tone="muted">{t(`goals.noPicks.${kind}`)}</Text>
      ) : (
        <>
          <Input
            label={t(`goals.pickSearch.${kind}`)}
            value={query}
            onChangeText={setQuery}
            autoCapitalize="none"
          />
          {shown.map((item) => {
            const checked = value.some((chosen) => chosen.id === item.id);
            return (
              <Pressable
                key={item.id}
                accessibilityRole="checkbox"
                accessibilityLabel={item.title}
                aria-checked={checked}
                onPress={() => {
                  onToggle({ id: item.id, title: item.title });
                }}
                className="min-h-10 flex-row items-center gap-2 rounded-md px-1 py-1.5 active:opacity-70"
              >
                <View
                  className={cx(
                    "h-5 w-5 items-center justify-center rounded-sm border",
                    checked ? "border-primary bg-primary" : "border-border",
                  )}
                >
                  {checked ? <Text variant="caption">✓</Text> : null}
                </View>
                <Text className="flex-1" numberOfLines={1}>
                  {item.title}
                </Text>
              </Pressable>
            );
          })}
        </>
      )}
    </View>
  );
}
