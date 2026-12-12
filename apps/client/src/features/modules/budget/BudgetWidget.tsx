import { useApi } from "@secondbrain/api-client/react";
import { Card, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";

import { formatAmount } from "@/lib/decimal";

import { BudgetBar } from "./BudgetBar";
import { BUDGET_KEY } from "./model";

/** The home screen's glance at this month's budget (K2); nothing until a category exists. */
export function BudgetWidget() {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const overview = useQuery({ queryKey: BUDGET_KEY, queryFn: () => api.budget.overview() });
  if (!overview.isSuccess || overview.data.categories.length === 0) return null;
  const { total_spent: spent, total_limit: limit, over_limit: over } = overview.data;
  const money = (value: string) => `${formatAmount(value, i18n.language)} TL`;
  const budget = "/budget" as Href;
  return (
    <Card
      className="gap-2"
      accessibilityLabel={t("budget.title")}
      onPress={() => {
        router.push(budget);
      }}
    >
      <Text variant="small" weight={600}>
        {t("budget.title")}
      </Text>
      <Text>{t("budget.spentOf", { spent: money(spent), limit: money(limit) })}</Text>
      <BudgetBar spent={spent} limit={limit} over={over > 0} />
      {over > 0 ? <Text tone="danger">{t("budget.categoriesOver", { count: over })}</Text> : null}
    </Card>
  );
}
