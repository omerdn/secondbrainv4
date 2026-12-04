import { EmptyState, IconButton, Text } from "@secondbrain/ui";
import { type Href, useRouter } from "expo-router";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useModuleAvailable } from "./useModules";

/**
 * A module's screen: its content while the module is available, otherwise a note with the way
 * to turn it on (M1). The server answers 404 to the module's routes meanwhile anyway.
 */
export function ModuleRoute({ moduleKey, children }: { moduleKey: string; children: ReactNode }) {
  const { t } = useTranslation();
  const router = useRouter();
  const available = useModuleAvailable(moduleKey);
  if (available === null) return <Text tone="muted">{t("common.loading")}</Text>;
  if (available) return children;
  const settings = "/settings" as Href;
  return (
    <View className="gap-3">
      <EmptyState title={t("modules.off")} description={t("modules.offHint")} />
      <View className="self-center">
        <IconButton
          icon="settings"
          label={t("modules.openSettings")}
          onPress={() => {
            router.push(settings);
          }}
        />
      </View>
    </View>
  );
}
