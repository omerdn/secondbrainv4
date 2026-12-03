import type { Activity } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

/** One activity event: who did what to which item, and when (PRD A1). */
export function ActivityLine({ event, names }: { event: Activity; names: Map<string, string> }) {
  const { t, i18n } = useTranslation();
  const who =
    event.actor_id === null
      ? t("teams.dashboard.system")
      : (names.get(event.actor_id) ?? t("teams.dashboard.someone"));
  const when = new Date(event.created_at).toLocaleString(i18n.language, {
    dateStyle: "short",
    timeStyle: "short",
  });
  return (
    <View className="gap-0.5 border-t border-border pt-2">
      <Text>{t(`teams.dashboard.activity.${event.kind}`, { who, title: event.item_title })}</Text>
      <Text variant="caption" tone="muted">
        {when}
      </Text>
    </View>
  );
}
