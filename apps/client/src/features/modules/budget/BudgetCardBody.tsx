import { useApi } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { formatAmount } from "@/lib/decimal";

import { BudgetBar } from "./BudgetBar";

/** A budget category's month inside its item card (K2). */
export function BudgetCardBody({ item }: { item: Item }) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const month = useQuery({
    queryKey: ["tracker", item.id, "summary"],
    queryFn: () => api.trackers.summary(item.id),
    enabled: item.deleted_at === null,
  });
  if (!month.isSuccess) return null;
  const money = (value: string) => `${formatAmount(value, i18n.language)} TL`;
  return (
    <>
      <Text variant="label" tone="muted" className="font-normal">
        {t("budget.spentOf", {
          spent: money(month.data.value ?? "0"),
          limit: money(month.data.target_value),
        })}
      </Text>
      <BudgetBar
        spent={month.data.value}
        limit={month.data.target_value}
        over={month.data.over_limit}
      />
    </>
  );
}
