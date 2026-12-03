import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  BudgetCategory,
  CreateSubscriptionRequest,
  Subscription,
  SubscriptionEvery,
} from "@secondbrain/api-types";
import { Button, Card, Input, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { formatAmount } from "@/lib/decimal";

import {
  BUDGET_KEY,
  parseSubscription,
  SUBSCRIPTIONS_KEY,
  type SubscriptionError,
  type SubscriptionField,
} from "./model";

const EVERY: SubscriptionEvery[] = ["month", "year"];

/** `day` (`YYYY-MM-DD`) in the language, e.g. "5 Aralık 2026". */
function formatDay(day: string, locale: string): string {
  return new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  }).format(new Date(`${day}T00:00:00Z`));
}

function Choice({
  label,
  selected,
  onPress,
}: {
  label: string;
  selected: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="radio"
      accessibilityState={{ selected }}
      accessibilityLabel={label}
      onPress={onPress}
      className={`rounded-full border px-3 py-1.5 ${
        selected ? "border-primary bg-primary/10" : "border-border"
      }`}
    >
      <Text>{label}</Text>
    </Pressable>
  );
}

function Row({ subscription, category }: { subscription: Subscription; category?: string }) {
  const { t, i18n } = useTranslation();
  const amount = `${formatAmount(subscription.amount, i18n.language)} TL`;
  return (
    <View className="gap-0.5 border-t border-border pt-2">
      <View className="flex-row flex-wrap justify-between gap-2">
        <Text className="font-semibold">{subscription.item.title}</Text>
        <Text>{t(`budget.subscriptions.per.${subscription.every}`, { amount })}</Text>
      </View>
      <Text tone="muted">
        {subscription.next_renewal === null
          ? t("budget.subscriptions.noNext")
          : t("budget.subscriptions.next", {
              date: formatDay(subscription.next_renewal, i18n.language),
            })}
      </Text>
      <Text tone="muted" variant="caption">
        {[
          category === undefined
            ? t("budget.subscriptions.noCategory")
            : t("budget.subscriptions.into", { name: category }),
          subscription.remind_days === null
            ? null
            : subscription.remind_days === 0
              ? t("budget.subscriptions.remindSameDay")
              : t("budget.subscriptions.remindBefore", { count: subscription.remind_days }),
        ]
          .filter((part) => part !== null)
          .join(" · ")}
      </Text>
    </View>
  );
}

function NewSubscription({ categories }: { categories: BudgetCategory[] }) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [amount, setAmount] = useState("");
  const [every, setEvery] = useState<SubscriptionEvery>("month");
  const [firstRenewal, setFirstRenewal] = useState("");
  const [remindDays, setRemindDays] = useState("");
  const [categoryId, setCategoryId] = useState<string | null>(null);
  const [error, setError] = useState<{
    field: SubscriptionField | "category";
    error: SubscriptionError;
  } | null>(null);
  const create = useIdempotentMutation<Subscription, CreateSubscriptionRequest>(
    (body, idempotencyKey) => api.budget.createSubscription(body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setName("");
        setAmount("");
        setFirstRenewal("");
        setRemindDays("");
        await client.invalidateQueries({ queryKey: BUDGET_KEY });
      },
    },
  );
  const chosen = categoryId ?? (categories.length === 1 ? categories[0]?.tracker.item.id : null);
  const submit = () => {
    const parsed = parseSubscription({ name, amount, firstRenewal, remindDays }, i18n.language);
    if ("error" in parsed) {
      setError(parsed);
      return;
    }
    if (chosen === null || chosen === undefined) {
      setError({ field: "category", error: "required" });
      return;
    }
    setError(null);
    create.mutate({
      name: parsed.name,
      amount: parsed.amount,
      every,
      first_renewal: parsed.firstRenewal,
      category_id: chosen,
      ...(parsed.remindDays === undefined ? {} : { remind_days: parsed.remindDays }),
    });
  };
  const message = (field: SubscriptionField) =>
    error?.field === field ? t(`budget.subscriptions.errors.${error.error}`) : undefined;
  return (
    <View className="gap-3 border-t border-border pt-3">
      <Text variant="label">{t("budget.subscriptions.new")}</Text>
      <Input
        label={t("budget.subscriptions.name")}
        value={name}
        maxLength={500}
        error={message("name")}
        onChangeText={setName}
      />
      <Input
        label={t("budget.subscriptions.amount")}
        value={amount}
        keyboardType="numbers-and-punctuation"
        error={message("amount")}
        onChangeText={setAmount}
      />
      <View accessibilityRole="radiogroup" className="flex-row flex-wrap gap-2">
        {EVERY.map((option) => (
          <Choice
            key={option}
            label={t(`budget.subscriptions.every.${option}`)}
            selected={every === option}
            onPress={() => {
              setEvery(option);
            }}
          />
        ))}
      </View>
      <Input
        label={t("budget.subscriptions.firstRenewal")}
        value={firstRenewal}
        placeholder="2026-12-05"
        error={message("firstRenewal")}
        onChangeText={setFirstRenewal}
      />
      <Input
        label={t("budget.subscriptions.remindDays")}
        value={remindDays}
        keyboardType="number-pad"
        error={message("remindDays")}
        onChangeText={setRemindDays}
      />
      <Text variant="caption" tone="muted">
        {t("budget.subscriptions.category")}
      </Text>
      <View accessibilityRole="radiogroup" className="flex-row flex-wrap gap-2">
        {categories.map((category) => (
          <Choice
            key={category.tracker.item.id}
            label={category.tracker.item.title}
            selected={chosen === category.tracker.item.id}
            onPress={() => {
              setCategoryId(category.tracker.item.id);
            }}
          />
        ))}
      </View>
      {error?.field === "category" ? (
        <Text tone="danger">{t("budget.subscriptions.errors.category")}</Text>
      ) : null}
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("budget.failed")}
        </Text>
      ) : null}
      <View className="self-start">
        <Button
          title={t("budget.subscriptions.add")}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      </View>
    </View>
  );
}

/**
 * Subscriptions (PRD M2, T6.2.2): each renews monthly or yearly, its fee is written to a budget
 * category on the day, and the creator may be reminded some days before.
 */
export function Subscriptions({ categories }: { categories: BudgetCategory[] }) {
  const { t } = useTranslation();
  const api = useApi();
  const list = useQuery({
    queryKey: SUBSCRIPTIONS_KEY,
    queryFn: () => api.budget.subscriptions(),
  });
  const names = new Map(categories.map((c) => [c.tracker.item.id, c.tracker.item.title]));
  return (
    <Card className="gap-3">
      <Text variant="label">{t("budget.subscriptions.title")}</Text>
      {list.isPending ? <Text tone="muted">{t("common.loading")}</Text> : null}
      {list.isError ? <Text tone="danger">{t("budget.subscriptions.loadFailed")}</Text> : null}
      {list.data?.length === 0 ? <Text tone="muted">{t("budget.subscriptions.empty")}</Text> : null}
      {list.data?.map((subscription) => (
        <Row
          key={subscription.item.id}
          subscription={subscription}
          category={names.get(subscription.category_id)}
        />
      ))}
      {categories.length === 0 ? (
        <Text tone="muted">{t("budget.subscriptions.needCategory")}</Text>
      ) : (
        <NewSubscription categories={categories} />
      )}
    </Card>
  );
}
