import { Button, EmptyState, Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useTagFilter } from "./TagFilterProvider";

/**
 * A screen that has items, none of them with the chosen tags (E6). `compact` fits a narrow
 * column such as the notebook menu: one line of text and a small button (T7.6.15).
 */
export function TagFilterEmpty({ compact = false }: { compact?: boolean }) {
  const { t } = useTranslation();
  const { clear } = useTagFilter();
  if (compact) {
    return (
      <View className="flex-row flex-wrap items-center gap-2 py-2">
        <Text variant="caption" tone="muted" className="flex-1">
          {t("tagFilter.noMatch")}
        </Text>
        <Button title={t("tagFilter.clear")} size="sm" variant="ghost" onPress={clear} />
      </View>
    );
  }
  return (
    <EmptyState
      title={t("tagFilter.noMatch")}
      action={{ title: t("tagFilter.clear"), onPress: clear }}
    />
  );
}
