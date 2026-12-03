import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  BudgetCategory,
  BudgetOverview,
  CreateBudgetCategoryRequest,
  CreateTrackerEntryRequest,
  TrackerEntry,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, Input, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { formatAmount, normalizeMoney } from "@/lib/decimal";

import { BudgetBar } from "./BudgetBar";
import { BUDGET_KEY, type CategoryError, parseCategory } from "./model";
import { Subscriptions } from "./Subscriptions";

function useMoney() {
  const { i18n } = useTranslation();
  return (value: string) => `${formatAmount(value, i18n.language)} TL`;
}

function Totals({ overview }: { overview: BudgetOverview }) {
  const { t } = useTranslation();
  const money = useMoney();
  const over = Number(overview.total_spent) > Number(overview.total_limit);
  return (
    <Card className="gap-2">
      <Text variant="caption" tone="muted">
        {t("budget.thisMonth")}
      </Text>
      <Text variant="heading">
        {t("budget.spentOf", {
          spent: money(overview.total_spent),
          limit: money(overview.total_limit),
        })}
      </Text>
      <BudgetBar spent={overview.total_spent} limit={overview.total_limit} over={over} />
      <Text tone="muted">{t("budget.left", { value: money(overview.total_remaining) })}</Text>
      {overview.over_limit > 0 ? (
        <Text tone="danger">{t("budget.categoriesOver", { count: overview.over_limit })}</Text>
      ) : null}
    </Card>
  );
}

function Category({ category }: { category: BudgetCategory }) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const money = useMoney();
  const { item } = category.tracker;
  const month = category.month;
  const [amount, setAmount] = useState("");
  const [invalid, setInvalid] = useState(false);
  const spend = useIdempotentMutation<TrackerEntry, CreateTrackerEntryRequest>(
    (body, idempotencyKey) => api.trackers.addEntry(item.id, body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setAmount("");
        await Promise.all([
          client.invalidateQueries({ queryKey: BUDGET_KEY }),
          client.invalidateQueries({ queryKey: ["tracker", item.id] }),
        ]);
      },
    },
  );
  const submit = () => {
    const value = normalizeMoney(amount, i18n.language);
    if (value === null || Number(value) <= 0) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    spend.mutate({ value });
  };
  const detail = `/trackers/${item.id}` as Href;
  return (
    <Card className="gap-2">
      <View className="flex-row flex-wrap items-center justify-between gap-2">
        <Text className="font-semibold">{item.title}</Text>
        <Button
          title={t("budget.history")}
          variant="ghost"
          size="sm"
          accessibilityLabel={t("budget.historyOf", { name: item.title })}
          onPress={() => {
            router.push(detail);
          }}
        />
      </View>
      <Text>
        {t("budget.spentOf", {
          spent: money(month.value ?? "0"),
          limit: money(month.target_value),
        })}
      </Text>
      <BudgetBar spent={month.value} limit={month.target_value} over={month.over_limit} />
      {month.over_limit ? (
        <Text tone="danger">{t("budget.over", { value: money(month.exceeded_by) })}</Text>
      ) : (
        <Text tone="muted">{t("budget.left", { value: money(month.remaining) })}</Text>
      )}
      <View className="flex-row items-end gap-2">
        <View className="flex-1">
          <Input
            label={t("budget.amountFor", { name: item.title })}
            value={amount}
            keyboardType="numbers-and-punctuation"
            error={invalid ? t("budget.errors.amount") : undefined}
            onChangeText={setAmount}
            onSubmitEditing={submit}
          />
        </View>
        <Button
          title={t("budget.spend")}
          accessibilityLabel={t("budget.spendOn", { name: item.title })}
          loading={spend.isPending}
          disabled={spend.isPending}
          onPress={submit}
        />
      </View>
      {spend.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("budget.failed")}
        </Text>
      ) : null}
    </Card>
  );
}

function NewCategory() {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [limit, setLimit] = useState("");
  const [error, setError] = useState<{ field: "name" | "limit"; error: CategoryError } | null>(
    null,
  );
  const create = useIdempotentMutation<BudgetCategory, CreateBudgetCategoryRequest>(
    (body, idempotencyKey) => api.budget.createCategory(body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setName("");
        setLimit("");
        await client.invalidateQueries({ queryKey: BUDGET_KEY });
      },
    },
  );
  const submit = () => {
    const parsed = parseCategory(name, limit, i18n.language);
    if ("error" in parsed) {
      setError(parsed);
      return;
    }
    setError(null);
    create.mutate({ name: parsed.name, monthly_limit: parsed.limit });
  };
  const message = (field: "name" | "limit") =>
    error?.field === field ? t(`budget.errors.${error.error}`) : undefined;
  return (
    <Card className="gap-3">
      <Text variant="label">{t("budget.newCategory")}</Text>
      <Input
        label={t("budget.categoryName")}
        value={name}
        maxLength={500}
        error={message("name")}
        onChangeText={setName}
      />
      <Input
        label={t("budget.monthlyLimit")}
        value={limit}
        keyboardType="numbers-and-punctuation"
        error={message("limit")}
        onChangeText={setLimit}
        onSubmitEditing={submit}
      />
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("budget.failed")}
        </Text>
      ) : null}
      <View className="self-start">
        <Button
          title={t("budget.addCategory")}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      </View>
    </Card>
  );
}

/** The budget (PRD M2, K2): this month's spending per category against its limit, and subscriptions. */
export function BudgetScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const overview = useQuery({ queryKey: BUDGET_KEY, queryFn: () => api.budget.overview() });
  if (overview.isPending) return <Text tone="muted">{t("common.loading")}</Text>;
  if (overview.isError) {
    return (
      <EmptyState
        title={t("budget.loadFailed")}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void overview.refetch();
          },
        }}
      />
    );
  }
  return (
    <View className="gap-3">
      {overview.data.categories.length === 0 ? (
        <EmptyState title={t("budget.empty")} description={t("budget.emptyHint")} />
      ) : (
        <>
          <Totals overview={overview.data} />
          {overview.data.categories.map((category) => (
            <Category key={category.tracker.item.id} category={category} />
          ))}
        </>
      )}
      <NewCategory />
      <Subscriptions categories={overview.data.categories} />
    </View>
  );
}
