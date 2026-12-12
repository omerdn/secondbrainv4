import { Card, SegmentedControl, Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useThemePreference } from "./AppTheme";
import { THEME_PREFERENCES } from "./preference";

/** Settings: the system, Gündüz, Akşam or Otomatik on this device (PRD UX8, T7.6.16, T7.8.7). */
export function ThemeSetting() {
  const { t } = useTranslation();
  const [preference, choose] = useThemePreference();
  return (
    <Card className="gap-3">
      <View className="gap-1">
        <Text variant="small" weight={600}>
          {t("settings.theme.title")}
        </Text>
        <Text variant="meta" tone="muted">
          {t("settings.theme.hint")}
        </Text>
        <Text variant="meta" tone="muted">
          {t("settings.theme.autoHint")}
        </Text>
      </View>
      <View style={{ maxWidth: 440 }}>
        <SegmentedControl
          label={t("settings.theme.title")}
          segments={THEME_PREFERENCES.map((option) => ({
            value: option,
            label: t(`settings.theme.${option}`),
          }))}
          value={preference}
          onChange={choose}
          fill
        />
      </View>
    </Card>
  );
}
