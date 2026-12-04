import type { TagOrder, TagOrderMode } from "@secondbrain/api-types";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import { Button, Card, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

/** The person's strip order, kept on the server so every device shows the same (E5a). */
export const TAG_ORDER_KEY = ["tags", "order"] as const;

const MODES: readonly TagOrderMode[] = ["recent", "custom"];

/** The strip's order mode; an unknown or failed answer reads as the default, "recent". */
export function useTagOrderMode(): TagOrderMode {
  const api = useApi();
  const order = useQuery({ queryKey: TAG_ORDER_KEY, queryFn: api.tags.order });
  return order.data?.mode ?? "recent";
}

/**
 * Settings: recently used tags first, or the person's own order (PRD E5a, T7.6.12). The order
 * itself is arranged on the Tags screen; this card only picks the mode.
 */
export function TagOrderSetting() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const mode = useTagOrderMode();
  const save = useIdempotentMutation<TagOrder, TagOrderMode>(
    (next, idempotencyKey) => api.tags.setOrder({ mode: next }, { idempotencyKey }),
    {
      onSuccess: async (order) => {
        client.setQueryData(TAG_ORDER_KEY, order);
        // The strip and the Tags screen come back in the new order.
        await client.invalidateQueries({ queryKey: ["tags"], exact: true });
      },
    },
  );
  return (
    <Card className="gap-3">
      <View className="gap-1">
        <Text variant="label">{t("settings.tagOrder.title")}</Text>
        <Text variant="caption" tone="muted">
          {t("settings.tagOrder.hint")}
        </Text>
      </View>
      <View className="flex-row flex-wrap gap-2" accessibilityRole="radiogroup">
        {MODES.map((option) => (
          <Button
            key={option}
            title={t(`settings.tagOrder.${option}`)}
            variant={mode === option ? "primary" : "secondary"}
            accessibilityRole="radio"
            accessibilityState={{ checked: mode === option }}
            loading={save.isPending && save.variables === option}
            onPress={() => {
              if (mode !== option) save.mutate(option);
            }}
          />
        ))}
      </View>
      {save.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("settings.tagOrder.failed")}
        </Text>
      ) : null}
    </Card>
  );
}
