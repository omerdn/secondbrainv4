import { Button, EmptyState, Icon } from "@secondbrain/ui";
import { Stack, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

/** Unknown routes (deep links, typed URLs on web). */
export default function NotFound() {
  const { t } = useTranslation();
  const router = useRouter();
  return (
    <>
      <Stack.Screen options={{ title: t("common.notFound.title") }} />
      <View className="flex-1 items-center justify-center bg-bg">
        <EmptyState icon={<Icon icon="search" />} title={t("common.notFound.title")} />
        <Button
          title={t("common.notFound.home")}
          accessibilityRole="link"
          onPress={() => {
            router.replace("/");
          }}
        />
      </View>
    </>
  );
}
