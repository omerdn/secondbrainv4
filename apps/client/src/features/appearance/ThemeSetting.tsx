import { Button, Card, Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useThemePreference } from "./AppTheme";
import { THEME_PREFERENCES } from "./preference";

/** Settings: follow the system, or always light or dark on this device (PRD UX8, T7.6.16). */
export function ThemeSetting() {
  const { t } = useTranslation();
  const [preference, choose] = useThemePreference();
  return (
    <Card className="gap-3">
      <View className="gap-1">
        <Text variant="label">{t("settings.theme.title")}</Text>
        <Text variant="caption" tone="muted">
          {t("settings.theme.hint")}
        </Text>
      </View>
      <View className="flex-row flex-wrap gap-2" accessibilityRole="radiogroup">
        {THEME_PREFERENCES.map((option) => (
          <Button
            key={option}
            title={t(`settings.theme.${option}`)}
            variant={preference === option ? "primary" : "secondary"}
            accessibilityRole="radio"
            accessibilityState={{ checked: preference === option }}
            onPress={() => {
              if (preference !== option) choose(option);
            }}
          />
        ))}
      </View>
    </Card>
  );
}
