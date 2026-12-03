import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  CreateTrackerEntryRequest,
  Tracker,
  TrackerEntry,
  TrackerSummary,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, Input, Text } from "@secondbrain/ui";
import { type QueryKey, useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { myPart, nextPart, parsePart, parseProgressItem, type ProgressError } from "./model";

/** The i18n namespaces of the progress modules; each has the same keys. */
export type ProgressNamespace = "series" | "books";

/** One item of a progress module, as the server lists it. */
export interface ProgressEntry<K extends string> {
  kind: K;
  tracker: Tracker;
  progress: TrackerSummary;
}

/** What a progress module tells the shared screen. */
export interface ProgressModule<K extends string> {
  /** The module's i18n namespace; its keys follow `series` in the locales. */
  ns: ProgressNamespace;
  /** A kind's name, e.g. "Dizi". */
  kindLabel: (t: TFunction, kind: K) => string;
  /** The label of a kind's total, e.g. "Bölüm sayısı". */
  totalLabel: (t: TFunction, kind: K) => string;
  queryKey: QueryKey;
  /** Its kinds; a single kind has one part (a film). */
  kinds: readonly { key: K; single: boolean }[];
  /** The most parts one item can have. */
  max: number;
  list: () => Promise<ProgressEntry<K>[]>;
  create: (
    body: { name: string; kind: K; total: number | undefined },
    idempotencyKey: string,
  ) => Promise<ProgressEntry<K>>;
}

function Bar({ value, total }: { value: number; total: number }) {
  const share = total > 0 ? Math.min(1, value / total) : 0;
  return (
    <View
      accessibilityRole="progressbar"
      accessibilityValue={{ min: 0, max: total, now: value }}
      className="h-1.5 overflow-hidden rounded-full bg-border"
    >
      <View className="h-full bg-primary" style={{ width: `${share * 100}%` }} />
    </View>
  );
}

interface CardProps<K extends string> {
  module: ProgressModule<K>;
  entry: ProgressEntry<K>;
  me: string | null;
}

/** Everyone's progress side by side, for an item shared with friends (AK5). */
function People<K extends string>({ module, entry, me }: CardProps<K>) {
  const { t } = useTranslation();
  const api = useApi();
  const { ns } = module;
  const { people } = entry.progress;
  const id = entry.tracker.item.id;
  const single = module.kinds.find((kind) => kind.key === entry.kind)?.single ?? false;
  const members = useQuery({
    queryKey: ["item", id, "members"],
    queryFn: () => api.items.members(id),
    enabled: people.length > 1,
  });
  if (people.length < 2) return null;
  const names = new Map((members.data?.members ?? []).map((m) => [m.user_id, m.display_name]));
  const total = Number(entry.progress.target_value);
  const ordered = [...people].sort(
    (a, b) =>
      Number(b.user_id === me) - Number(a.user_id === me) || Number(b.value) - Number(a.value),
  );
  return (
    <View className="gap-2 border-t border-border pt-2">
      <Text variant="caption" tone="muted">
        {t(`${ns}.together`)}
      </Text>
      {ordered.map((person) => {
        const name =
          person.user_id === me
            ? t(`${ns}.you`)
            : (names.get(person.user_id) ?? t(`${ns}.formerMember`));
        const where = single
          ? t(`${ns}.singleDone`)
          : t(`${ns}.partOf`, { part: person.value, total });
        return (
          <View key={person.user_id} className="gap-1">
            <View className="flex-row justify-between gap-2">
              <Text>{name}</Text>
              <Text accessibilityLabel={t(`${ns}.personAt`, { name, where })}>{where}</Text>
            </View>
            <Bar value={Number(person.value)} total={total} />
          </View>
        );
      })}
    </View>
  );
}

function EntryCard<K extends string>({ module, entry, me }: CardProps<K>) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const { ns } = module;
  const { item } = entry.tracker;
  const single = module.kinds.find((kind) => kind.key === entry.kind)?.single ?? false;
  const total = Number(entry.progress.target_value);
  const mine = myPart(entry.progress.people, me);
  const next = nextPart(entry.progress, me);
  const [part, setPart] = useState("");
  const [invalid, setInvalid] = useState(false);
  const record = useIdempotentMutation<TrackerEntry, CreateTrackerEntryRequest>(
    (body, idempotencyKey) => api.trackers.addEntry(item.id, body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setPart("");
        await Promise.all([
          client.invalidateQueries({ queryKey: module.queryKey }),
          client.invalidateQueries({ queryKey: ["tracker", item.id] }),
        ]);
      },
    },
  );
  const save = (value: number) => {
    record.mutate({ value: String(value) });
  };
  const submit = () => {
    const value = parsePart(part, entry.progress);
    if (value === null) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    save(value);
  };
  const detail = `/trackers/${item.id}` as Href;
  return (
    <Card className="gap-2">
      <View className="flex-row flex-wrap items-center justify-between gap-2">
        <View className="flex-1">
          <Text className="font-semibold">{item.title}</Text>
          <Text variant="caption" tone="muted">
            {module.kindLabel(t, entry.kind)}
          </Text>
        </View>
        <Button
          title={t(`${ns}.details`)}
          variant="ghost"
          size="sm"
          accessibilityLabel={t(`${ns}.detailsOf`, { name: item.title })}
          onPress={() => {
            router.push(detail);
          }}
        />
      </View>
      {single ? (
        <>
          <Text tone={mine >= 1 ? "default" : "muted"}>
            {mine >= 1 ? t(`${ns}.youDidSingle`) : t(`${ns}.singleNotDone`)}
          </Text>
          {mine >= 1 ? null : (
            <View className="self-start">
              <Button
                title={t(`${ns}.markSingle`)}
                accessibilityLabel={t(`${ns}.markSingleOf`, { name: item.title })}
                loading={record.isPending}
                disabled={record.isPending}
                onPress={() => {
                  save(1);
                }}
              />
            </View>
          )}
        </>
      ) : (
        <>
          <Text>
            {mine >= total
              ? t(`${ns}.finished`, { total })
              : mine === 0
                ? t(`${ns}.notStarted`, { total })
                : t(`${ns}.youAt`, { part: mine, total })}
          </Text>
          <Bar value={mine} total={total} />
          {mine >= total ? null : (
            <View className="flex-row flex-wrap items-end gap-2">
              <Button
                title={t(`${ns}.next`, { part: next })}
                accessibilityLabel={t(`${ns}.nextOf`, { part: next, name: item.title })}
                loading={record.isPending}
                disabled={record.isPending}
                onPress={() => {
                  save(next);
                }}
              />
              <View className="min-w-40 flex-1">
                <Input
                  label={t(`${ns}.partFor`, { name: item.title })}
                  value={part}
                  keyboardType="number-pad"
                  error={invalid ? t(`${ns}.errors.part`, { total }) : undefined}
                  onChangeText={setPart}
                  onSubmitEditing={submit}
                />
              </View>
              <Button
                title={t(`${ns}.save`)}
                variant="secondary"
                accessibilityLabel={t(`${ns}.saveOf`, { name: item.title })}
                disabled={record.isPending}
                onPress={submit}
              />
            </View>
          )}
        </>
      )}
      {record.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t(`${ns}.failed`)}
        </Text>
      ) : null}
      <People module={module} entry={entry} me={me} />
    </Card>
  );
}

function NewEntry<K extends string>({ module }: { module: ProgressModule<K> }) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { ns } = module;
  const [name, setName] = useState("");
  const [kind, setKind] = useState<K | undefined>(module.kinds[0]?.key);
  const [total, setTotal] = useState("");
  const [error, setError] = useState<{ field: "name" | "total"; error: ProgressError } | null>(
    null,
  );
  const single = module.kinds.find((option) => option.key === kind)?.single ?? false;
  const create = useIdempotentMutation<
    ProgressEntry<K>,
    { name: string; kind: K; total: number | undefined }
  >((body, idempotencyKey) => module.create(body, idempotencyKey), {
    onSuccess: async () => {
      setName("");
      setTotal("");
      await client.invalidateQueries({ queryKey: module.queryKey });
    },
  });
  const submit = () => {
    if (kind === undefined) return;
    const parsed = parseProgressItem(name, single, total, module.max);
    if ("error" in parsed) {
      setError(parsed);
      return;
    }
    setError(null);
    create.mutate({ name: parsed.name, kind, total: parsed.total });
  };
  const message = (field: "name" | "total") =>
    error?.field === field ? t(`${ns}.errors.${error.error}`) : undefined;
  return (
    <Card className="gap-3">
      <Text variant="label">{t(`${ns}.new`)}</Text>
      <View accessibilityRole="radiogroup" className="flex-row gap-2">
        {module.kinds.map((option) => (
          <Pressable
            key={option.key}
            accessibilityRole="radio"
            accessibilityState={{ selected: kind === option.key }}
            accessibilityLabel={module.kindLabel(t, option.key)}
            onPress={() => {
              setKind(option.key);
            }}
            className={`rounded-full border px-3 py-1.5 ${
              kind === option.key ? "border-primary bg-primary/10" : "border-border"
            }`}
          >
            <Text>{module.kindLabel(t, option.key)}</Text>
          </Pressable>
        ))}
      </View>
      <Input
        label={t(`${ns}.name`)}
        value={name}
        maxLength={500}
        error={message("name")}
        onChangeText={setName}
      />
      {single ? null : (
        <Input
          label={kind === undefined ? "" : module.totalLabel(t, kind)}
          value={total}
          keyboardType="number-pad"
          error={message("total")}
          onChangeText={setTotal}
          onSubmitEditing={submit}
        />
      )}
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t(`${ns}.failed`)}
        </Text>
      ) : null}
      <View className="self-start">
        <Button
          title={t(`${ns}.add`)}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      </View>
    </Card>
  );
}

/**
 * A progress module's screen (PRD M3, AK5): its items with the reader's furthest part, friends'
 * progress side by side, and a form to add one.
 */
export function ProgressScreen<K extends string>({
  module,
  me,
}: {
  module: ProgressModule<K>;
  me: string | null;
}) {
  const { t } = useTranslation();
  const entries = useQuery({ queryKey: module.queryKey, queryFn: module.list });
  if (entries.isPending) return <Text tone="muted">{t("common.loading")}</Text>;
  if (entries.isError) {
    return (
      <EmptyState
        title={t(`${module.ns}.loadFailed`)}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void entries.refetch();
          },
        }}
      />
    );
  }
  return (
    <View className="gap-3">
      {entries.data.length === 0 ? (
        <EmptyState title={t(`${module.ns}.empty`)} description={t(`${module.ns}.emptyHint`)} />
      ) : (
        entries.data.map((entry) => (
          <EntryCard key={entry.tracker.item.id} module={module} entry={entry} me={me} />
        ))
      )}
      <NewEntry module={module} />
    </View>
  );
}
