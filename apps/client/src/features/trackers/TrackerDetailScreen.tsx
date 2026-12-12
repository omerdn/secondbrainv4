import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  CreateTrackerEntryRequest,
  Tracker,
  TrackerEntry,
  TrackerSummary,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, IconButton, Input, Text, SplitLayout } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import { formatDay } from "@/lib/dates";
import { useDetail } from "@/lib/detail";
import { isOwnerOnly, useItemPermissions } from "@/lib/items";
import { ItemLinksCard } from "@/lib/links";
import { ItemTagsCard } from "@/lib/tags";

import { HistoryChart } from "./HistoryChart";
import {
  addDays,
  dailySeries,
  formatAmount,
  HISTORY_DAYS,
  normalizeDecimal,
  progressShare,
  sideBySide,
} from "./model";

/** Most pages read for the chart: 1,000 entries over two weeks. */
const HISTORY_PAGES = 5;
const RECENT_ENTRIES = 10;

/**
 * Everyone's value in the period, side by side, for a tracker shared with friends (AK5). Hidden
 * while only one person has an entry.
 */
function PeopleProgress({ tracker, summary }: { tracker: Tracker; summary: TrackerSummary }) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const { state } = useSession();
  const me = state.status === "signedIn" ? state.user.id : null;
  const members = useQuery({
    queryKey: ["item", tracker.item.id, "members"],
    queryFn: () => api.items.members(tracker.item.id),
    enabled: summary.people.length > 1,
  });
  if (summary.people.length < 2) return null;
  const names = new Map((members.data?.members ?? []).map((m) => [m.user_id, m.display_name]));
  const largest = Math.max(...summary.people.map((p) => Number(p.value)), 0);
  return (
    <View className="gap-2 border-t border-border pt-2">
      <Text variant="meta" tone="muted">
        {t("trackers.sideBySide")}
      </Text>
      {sideBySide(summary.people, me).map((person) => {
        const name =
          person.user_id === me
            ? t("trackers.you")
            : (names.get(person.user_id) ?? t("trackers.formerMember"));
        const value = `${formatAmount(person.value, i18n.language)} ${tracker.unit}`;
        return (
          <View key={person.user_id} className="gap-1">
            <View className="flex-row justify-between gap-2">
              <Text>{name}</Text>
              <Text accessibilityLabel={t("trackers.personValue", { name, value })}>{value}</Text>
            </View>
            <View className="h-1.5 overflow-hidden rounded-full bg-border">
              <View
                className="h-full bg-primary"
                style={{ width: `${largest > 0 ? (Number(person.value) / largest) * 100 : 0}%` }}
              />
            </View>
          </View>
        );
      })}
    </View>
  );
}

function SummaryCard({ tracker, summary }: { tracker: Tracker; summary: TrackerSummary }) {
  const { t, i18n } = useTranslation();
  const amount = (value: string) => `${formatAmount(value, i18n.language)} ${tracker.unit}`;
  const limit = tracker.direction === "limit";
  const share = progressShare(summary.value, summary.target_value);
  const period =
    summary.period_start !== null && summary.period_end !== null
      ? `${summary.period_start} – ${summary.period_end}`
      : t("trackers.period.total");
  return (
    <Card className="gap-2">
      <Text variant="meta" tone="muted">
        {period}
      </Text>
      <Text variant="section">
        {t(limit ? "trackers.usedOf" : "trackers.doneOf", {
          value: amount(summary.value ?? "0"),
          target: amount(summary.target_value),
        })}
      </Text>
      <View
        accessibilityRole="progressbar"
        accessibilityValue={{ min: 0, max: 100, now: Math.round(share * 100) }}
        className="h-2 overflow-hidden rounded-full bg-border"
      >
        <View
          className={summary.over_limit ? "h-full bg-danger" : "h-full bg-primary"}
          style={{ width: `${share * 100}%` }}
        />
      </View>
      {summary.over_limit ? (
        <Text tone="danger">{t("trackers.overLimit", { value: amount(summary.exceeded_by) })}</Text>
      ) : (
        <Text tone="muted">{t("trackers.remaining", { value: amount(summary.remaining) })}</Text>
      )}
      <PeopleProgress tracker={tracker} summary={summary} />
    </Card>
  );
}

function EntryForm({ id, unit }: { id: string; unit: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [value, setValue] = useState("");
  const [note, setNote] = useState("");
  const [invalid, setInvalid] = useState(false);
  const add = useIdempotentMutation<TrackerEntry, CreateTrackerEntryRequest>(
    (body, idempotencyKey) => api.trackers.addEntry(id, body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setValue("");
        setNote("");
        await client.invalidateQueries({ queryKey: ["tracker", id] });
      },
    },
  );
  const submit = () => {
    const parsed = normalizeDecimal(value);
    if (parsed === null) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    const trimmed = note.trim();
    add.mutate(trimmed === "" ? { value: parsed } : { value: parsed, note: trimmed });
  };
  return (
    <Card className="gap-3">
      <Text variant="small" weight={600}>
        {t("trackers.addEntry")}
      </Text>
      <Input
        label={t("trackers.fields.value", { unit })}
        value={value}
        keyboardType="numbers-and-punctuation"
        error={invalid ? t("trackers.errors.invalidNumber") : undefined}
        onChangeText={setValue}
      />
      <Input
        label={t("trackers.fields.note")}
        value={note}
        maxLength={500}
        onChangeText={setNote}
      />
      {add.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("trackers.saveFailed")}
        </Text>
      ) : null}
      <Button
        title={t("trackers.saveEntry")}
        loading={add.isPending}
        disabled={add.isPending}
        onPress={submit}
      />
    </Card>
  );
}

/**
 * One of the recent entries. Its author or the tracker's owner may delete it after a second
 * press (K4); the summary and history are read again afterwards.
 */
function EntryRow({
  tracker,
  entry,
  unit,
  canDelete,
}: {
  tracker: string;
  entry: TrackerEntry;
  unit: string;
  canDelete: boolean;
}) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const remove = useIdempotentMutation<void, string>(
    (entryId, idempotencyKey) => api.trackers.deleteEntry(tracker, entryId, { idempotencyKey }),
    {
      onSuccess: async () => {
        setConfirming(false);
        await client.invalidateQueries({ queryKey: ["tracker", tracker] });
        await client.invalidateQueries({ queryKey: ["goal"] });
      },
    },
  );
  const amount = `${formatAmount(entry.value, i18n.language)} ${unit}`;
  return (
    <View className="gap-1">
      <View className="flex-row items-center justify-between gap-3">
        <Text variant="meta" tone="muted">
          {formatDay(entry.local_date)}
        </Text>
        <Text variant="meta" className="flex-1">
          {entry.note ?? ""}
        </Text>
        <Text variant="small" weight={600}>
          {amount}
        </Text>
        {!canDelete ? null : confirming ? (
          <>
            <Button
              title={t("trackers.confirmDeleteEntry")}
              size="sm"
              variant="danger"
              loading={remove.isPending}
              onPress={() => {
                remove.mutate(entry.id);
              }}
            />
            <IconButton
              icon="close"
              label={t("trackers.cancel")}
              onPress={() => {
                remove.reset();
                setConfirming(false);
              }}
            />
          </>
        ) : (
          <IconButton
            icon="delete"
            tone="danger"
            label={`${t("trackers.deleteEntry")}: ${formatDay(entry.local_date)} ${amount}`}
            onPress={() => {
              setConfirming(true);
            }}
          />
        )}
      </View>
      {remove.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("trackers.deleteFailed")}
        </Text>
      ) : null}
    </View>
  );
}

/** The owner moves the tracker to the trash, restorable for 30 days (K4, N4, V6). */
function DeleteTrackerCard({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const { current, close } = useDetail();
  const [confirming, setConfirming] = useState(false);
  const remove = useIdempotentMutation<unknown, string>(
    (trackerId, idempotencyKey) => api.items.trash(trackerId, { idempotencyKey }),
    {
      onSuccess: async () => {
        await client.invalidateQueries({ queryKey: ["trackers"] });
        await client.invalidateQueries({ queryKey: ["tracker", id] });
        await client.invalidateQueries({ queryKey: ["item", id] });
        await client.invalidateQueries({ queryKey: ["goal"] });
        if (current?.id === id) {
          close();
          return;
        }
        const href = "/trackers" as Href;
        router.replace(href);
      },
    },
  );
  return (
    <Card className="gap-2">
      <Text tone="muted">{t("trackers.deleteTrackerHint")}</Text>
      {confirming ? (
        <View className="flex-row items-center gap-2">
          <Button
            title={t("trackers.confirmDeleteTracker")}
            size="sm"
            variant="danger"
            loading={remove.isPending}
            onPress={() => {
              remove.mutate(id);
            }}
          />
          <IconButton
            icon="close"
            label={t("trackers.cancel")}
            onPress={() => {
              remove.reset();
              setConfirming(false);
            }}
          />
        </View>
      ) : (
        <View className="self-start">
          <IconButton
            icon="delete"
            tone="danger"
            variant="labeled"
            label={t("trackers.deleteTracker")}
            onPress={() => {
              setConfirming(true);
            }}
          />
        </View>
      )}
      {remove.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {isOwnerOnly(remove.error) ? t("trackers.ownerOnly") : t("trackers.deleteFailed")}
        </Text>
      ) : null}
    </Card>
  );
}

/** A tracker: its current period, new entries and history (PRD K1–K3). */
export function TrackerDetailScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const { state } = useSession();
  const me = state.status === "signedIn" ? state.user.id : null;
  // V6: deleting the tracker, and someone else's entry, is the owner's (K4).
  const isOwner = useItemPermissions(id)?.includes("delete") ?? false;
  const tracker = useQuery({
    queryKey: ["tracker", id, "definition"],
    queryFn: () => api.trackers.get(id),
  });
  const summary = useQuery({
    queryKey: ["tracker", id, "summary"],
    queryFn: () => api.trackers.summary(id),
    enabled: tracker.isSuccess,
  });
  const today = summary.data?.today;
  const history = useQuery({
    queryKey: ["tracker", id, "history", today],
    enabled: today !== undefined,
    queryFn: async () => {
      const last = today ?? "";
      const entries: TrackerEntry[] = [];
      let cursor: string | undefined;
      for (let page = 0; page < HISTORY_PAGES; page += 1) {
        const result = await api.trackers.entries(id, {
          from: addDays(last, 1 - HISTORY_DAYS),
          to: last,
          limit: 200,
          cursor,
        });
        entries.push(...result.items);
        if (result.next_cursor === null) {
          break;
        }
        cursor = result.next_cursor;
      }
      return entries;
    },
  });

  if (tracker.isPending) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  if (tracker.isError) {
    const notFound = tracker.error instanceof ApiError && tracker.error.status === 404;
    return (
      <Screen title={t("nav.trackers")}>
        {notFound ? (
          <EmptyState
            title={t("items.detail.notFound")}
            description={t("items.detail.notFoundHint")}
          />
        ) : (
          <EmptyState
            title={t("trackers.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void tracker.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }

  const { unit, aggregation, item } = tracker.data;
  return (
    <Screen title={item.title} item={item.id}>
      <SplitLayout
        main={
          <>
            {item.description === null || item.description.trim() === "" ? null : (
              <Text tone="muted">{item.description}</Text>
            )}
            {item.deleted_at === null ? <EntryForm id={id} unit={unit} /> : null}
            <Card className="gap-3">
              <Text variant="small" weight={600}>
                {t("trackers.history")}
              </Text>
              {history.isSuccess && today !== undefined ? (
                <HistoryChart series={dailySeries(history.data, aggregation, today)} unit={unit} />
              ) : history.isError ? (
                <IconButton
                  icon="retry"
                  label={t("items.detail.retry")}
                  onPress={() => {
                    void history.refetch();
                  }}
                />
              ) : (
                <Text tone="muted">{t("common.loading")}</Text>
              )}
              {history.data?.slice(0, RECENT_ENTRIES).map((entry) => (
                <EntryRow
                  key={entry.id}
                  tracker={id}
                  entry={entry}
                  unit={unit}
                  canDelete={
                    item.deleted_at === null &&
                    tracker.data.owner_kind === "standalone" &&
                    (entry.user_id === me || isOwner)
                  }
                />
              ))}
            </Card>
          </>
        }
        aside={
          <>
            {summary.isSuccess ? (
              <SummaryCard tracker={tracker.data} summary={summary.data} />
            ) : summary.isError ? (
              <EmptyState
                title={t("trackers.loadFailed")}
                action={{
                  title: t("items.detail.retry"),
                  onPress: () => {
                    void summary.refetch();
                  },
                }}
              />
            ) : (
              <Text tone="muted">{t("common.loading")}</Text>
            )}
            <ItemTagsCard itemId={id} readOnly={item.deleted_at !== null} />
            <ItemLinksCard itemId={id} kind="tracker" readOnly={item.deleted_at !== null} />
            {isOwner && item.deleted_at === null && tracker.data.owner_kind === "standalone" ? (
              <DeleteTrackerCard id={id} />
            ) : null}
          </>
        }
      />
    </Screen>
  );
}
