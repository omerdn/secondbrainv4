import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  CalorieLimit,
  CreateCalorieLimitRequest,
  CreateTrackerEntryRequest,
  TrackerEntry,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, Input, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { CALORIES_KEY, dayShare, MAX_DAILY_LIMIT, parseKcal } from "./model";

/** The most kcal one meal can have. */
const MAX_MEAL = 20_000;

function DayBar({ value, limit, over }: { value: string | null; limit: string; over: boolean }) {
  const share = dayShare(value, limit);
  return (
    <View
      accessibilityRole="progressbar"
      accessibilityValue={{ min: 0, max: 100, now: Math.round(share * 100) }}
      className="h-2 overflow-hidden rounded-full bg-border"
    >
      <View
        className={over ? "h-full bg-danger" : "h-full bg-primary"}
        style={{ width: `${share * 100}%` }}
      />
    </View>
  );
}

function Meals({ limit }: { limit: CalorieLimit }) {
  const { t } = useTranslation();
  const api = useApi();
  const id = limit.tracker.item.id;
  const day = limit.today.today;
  const meals = useQuery({
    queryKey: ["tracker", id, "entries", day],
    queryFn: () => api.trackers.entries(id, { from: day, to: day }),
  });
  if (!meals.isSuccess || meals.data.items.length === 0) return null;
  return (
    <View className="gap-1 border-t border-border pt-2">
      <Text variant="caption" tone="muted">
        {t("calories.todaysMeals")}
      </Text>
      {meals.data.items.map((meal) => (
        <View key={meal.id} className="flex-row justify-between gap-2">
          <Text>{meal.note ?? t("calories.meal")}</Text>
          <Text tone="muted">{t("calories.kcal", { value: meal.value })}</Text>
        </View>
      ))}
    </View>
  );
}

function LimitCard({ limit }: { limit: CalorieLimit }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const { item } = limit.tracker;
  const { today } = limit;
  const [meal, setMeal] = useState("");
  const [kcal, setKcal] = useState("");
  const [invalid, setInvalid] = useState(false);
  const add = useIdempotentMutation<TrackerEntry, CreateTrackerEntryRequest>(
    (body, idempotencyKey) => api.trackers.addEntry(item.id, body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setMeal("");
        setKcal("");
        await Promise.all([
          client.invalidateQueries({ queryKey: CALORIES_KEY }),
          client.invalidateQueries({ queryKey: ["tracker", item.id] }),
        ]);
      },
    },
  );
  const submit = () => {
    const value = parseKcal(kcal, MAX_MEAL);
    if (value === null) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    const note = meal.trim();
    add.mutate({ value: String(value), ...(note === "" ? {} : { note }) });
  };
  const detail = `/trackers/${item.id}` as Href;
  return (
    <Card className="gap-2">
      <View className="flex-row flex-wrap items-center justify-between gap-2">
        <Text className="font-semibold">{item.title}</Text>
        <Button
          title={t("calories.history")}
          variant="ghost"
          size="sm"
          accessibilityLabel={t("calories.historyOf", { name: item.title })}
          onPress={() => {
            router.push(detail);
          }}
        />
      </View>
      <Text variant="heading">
        {t("calories.todayOf", { value: today.value ?? "0", limit: today.target_value })}
      </Text>
      <DayBar value={today.value} limit={today.target_value} over={today.over_limit} />
      {today.over_limit ? (
        <Text tone="danger">{t("calories.over", { value: today.exceeded_by })}</Text>
      ) : (
        <Text tone="muted">{t("calories.left", { value: today.remaining })}</Text>
      )}
      <View className="flex-row flex-wrap items-end gap-2">
        <View className="min-w-40 flex-1">
          <Input
            label={t("calories.mealFor", { name: item.title })}
            value={meal}
            maxLength={500}
            onChangeText={setMeal}
          />
        </View>
        <View className="w-28">
          <Input
            label={t("calories.kcalFor", { name: item.title })}
            value={kcal}
            keyboardType="number-pad"
            onChangeText={setKcal}
            onSubmitEditing={submit}
          />
        </View>
        <Button
          title={t("calories.add")}
          accessibilityLabel={t("calories.addTo", { name: item.title })}
          loading={add.isPending}
          disabled={add.isPending}
          onPress={submit}
        />
      </View>
      {invalid ? <Text tone="danger">{t("calories.errors.meal")}</Text> : null}
      {add.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("calories.failed")}
        </Text>
      ) : null}
      <Meals limit={limit} />
    </Card>
  );
}

function NewLimit() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState<string>(() => t("calories.defaultName"));
  const [limit, setLimit] = useState("");
  const [error, setError] = useState<"name" | "limit" | null>(null);
  const create = useIdempotentMutation<CalorieLimit, CreateCalorieLimitRequest>(
    (body, idempotencyKey) => api.calories.create(body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setLimit("");
        await client.invalidateQueries({ queryKey: CALORIES_KEY });
      },
    },
  );
  const submit = () => {
    const trimmed = name.trim();
    if (trimmed === "") {
      setError("name");
      return;
    }
    const value = parseKcal(limit, MAX_DAILY_LIMIT);
    if (value === null) {
      setError("limit");
      return;
    }
    setError(null);
    create.mutate({ name: trimmed, daily_limit: value });
  };
  return (
    <Card className="gap-3">
      <Text variant="label">{t("calories.new")}</Text>
      <Input
        label={t("calories.name")}
        value={name}
        maxLength={500}
        error={error === "name" ? t("calories.errors.name") : undefined}
        onChangeText={setName}
      />
      <Input
        label={t("calories.dailyLimit")}
        value={limit}
        keyboardType="number-pad"
        error={error === "limit" ? t("calories.errors.limit") : undefined}
        onChangeText={setLimit}
        onSubmitEditing={submit}
      />
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("calories.failed")}
        </Text>
      ) : null}
      <View className="self-start">
        <Button
          title={t("calories.create")}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      </View>
    </Card>
  );
}

/** Calories (PRD M3, K2): today's meals against a daily limit. */
export function CaloriesScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const limits = useQuery({ queryKey: CALORIES_KEY, queryFn: () => api.calories.list() });
  if (limits.isPending) return <Text tone="muted">{t("common.loading")}</Text>;
  if (limits.isError) {
    return (
      <EmptyState
        title={t("calories.loadFailed")}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void limits.refetch();
          },
        }}
      />
    );
  }
  return (
    <View className="gap-3">
      {limits.data.length === 0 ? (
        <EmptyState title={t("calories.empty")} description={t("calories.emptyHint")} />
      ) : (
        limits.data.map((limit) => <LimitCard key={limit.tracker.item.id} limit={limit} />)
      )}
      {limits.data.length === 0 ? <NewLimit /> : null}
    </View>
  );
}
