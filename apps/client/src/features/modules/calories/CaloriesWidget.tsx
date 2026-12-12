import { useApi } from "@secondbrain/api-client/react";
import { Card, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";

import { CALORIES_KEY } from "./model";

/** The home screen's glance at today's calories; nothing until a limit exists. */
export function CaloriesWidget() {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const limits = useQuery({ queryKey: CALORIES_KEY, queryFn: () => api.calories.list() });
  const first = limits.data?.[0];
  if (first === undefined) return null;
  const { today } = first;
  const href = "/calories" as Href;
  return (
    <Card
      className="gap-1"
      accessibilityLabel={t("calories.title")}
      onPress={() => {
        router.push(href);
      }}
    >
      <Text variant="small" weight={600}>
        {t("calories.title")}
      </Text>
      <Text tone={today.over_limit ? "danger" : "default"}>
        {t("calories.todayOf", { value: today.value ?? "0", limit: today.target_value })}
      </Text>
    </Card>
  );
}
