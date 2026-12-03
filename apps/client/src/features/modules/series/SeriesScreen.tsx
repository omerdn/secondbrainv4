import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  CreateShowRequest,
  CreateTrackerEntryRequest,
  Show,
  ShowKind,
  TrackerEntry,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, Input, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { useSession } from "@/features/auth";

import {
  myEpisode,
  nextEpisode,
  parseEpisode,
  parseShow,
  SERIES_KEY,
  type ShowError,
} from "./model";

const KINDS: ShowKind[] = ["series", "film"];

function useMe(): string | null {
  const { state } = useSession();
  return state.status === "signedIn" ? state.user.id : null;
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

/** Everyone's progress side by side, for a show shared with friends (AK5). */
function People({ show }: { show: Show }) {
  const { t } = useTranslation();
  const api = useApi();
  const me = useMe();
  const { people } = show.progress;
  const id = show.tracker.item.id;
  const members = useQuery({
    queryKey: ["item", id, "members"],
    queryFn: () => api.items.members(id),
    enabled: people.length > 1,
  });
  if (people.length < 2) return null;
  const names = new Map((members.data?.members ?? []).map((m) => [m.user_id, m.display_name]));
  const total = Number(show.progress.target_value);
  const ordered = [...people].sort(
    (a, b) =>
      Number(b.user_id === me) - Number(a.user_id === me) || Number(b.value) - Number(a.value),
  );
  return (
    <View className="gap-2 border-t border-border pt-2">
      <Text variant="caption" tone="muted">
        {t("series.together")}
      </Text>
      {ordered.map((person) => {
        const name =
          person.user_id === me
            ? t("series.you")
            : (names.get(person.user_id) ?? t("series.formerMember"));
        const where =
          show.kind === "film"
            ? t("series.watched")
            : t("series.episodeOf", { episode: person.value, total });
        return (
          <View key={person.user_id} className="gap-1">
            <View className="flex-row justify-between gap-2">
              <Text>{name}</Text>
              <Text accessibilityLabel={t("series.personAt", { name, where })}>{where}</Text>
            </View>
            <Bar value={Number(person.value)} total={total} />
          </View>
        );
      })}
    </View>
  );
}

function ShowCard({ show }: { show: Show }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const me = useMe();
  const { item } = show.tracker;
  const total = Number(show.progress.target_value);
  const mine = myEpisode(show.progress.people, me);
  const [episode, setEpisode] = useState("");
  const [invalid, setInvalid] = useState(false);
  const record = useIdempotentMutation<TrackerEntry, CreateTrackerEntryRequest>(
    (body, idempotencyKey) => api.trackers.addEntry(item.id, body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setEpisode("");
        await Promise.all([
          client.invalidateQueries({ queryKey: SERIES_KEY }),
          client.invalidateQueries({ queryKey: ["tracker", item.id] }),
        ]);
      },
    },
  );
  const save = (value: number) => {
    record.mutate({ value: String(value) });
  };
  const submit = () => {
    const value = parseEpisode(episode, show);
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
            {t(`series.kinds.${show.kind}`)}
          </Text>
        </View>
        <Button
          title={t("series.details")}
          variant="ghost"
          size="sm"
          accessibilityLabel={t("series.detailsOf", { name: item.title })}
          onPress={() => {
            router.push(detail);
          }}
        />
      </View>
      {show.kind === "film" ? (
        <>
          <Text tone={mine >= 1 ? "default" : "muted"}>
            {mine >= 1 ? t("series.youWatched") : t("series.notWatched")}
          </Text>
          {mine >= 1 ? null : (
            <View className="self-start">
              <Button
                title={t("series.markWatched")}
                accessibilityLabel={t("series.markWatchedOf", { name: item.title })}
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
              ? t("series.finished", { total })
              : mine === 0
                ? t("series.notStarted", { total })
                : t("series.youAt", { episode: mine, total })}
          </Text>
          <Bar value={mine} total={total} />
          {mine >= total ? null : (
            <View className="flex-row flex-wrap items-end gap-2">
              <Button
                title={t("series.next", { episode: nextEpisode(show, me) })}
                accessibilityLabel={t("series.nextOf", {
                  episode: nextEpisode(show, me),
                  name: item.title,
                })}
                loading={record.isPending}
                disabled={record.isPending}
                onPress={() => {
                  save(nextEpisode(show, me));
                }}
              />
              <View className="min-w-40 flex-1">
                <Input
                  label={t("series.episodeFor", { name: item.title })}
                  value={episode}
                  keyboardType="number-pad"
                  error={invalid ? t("series.errors.episode", { total }) : undefined}
                  onChangeText={setEpisode}
                  onSubmitEditing={submit}
                />
              </View>
              <Button
                title={t("series.save")}
                variant="secondary"
                accessibilityLabel={t("series.saveOf", { name: item.title })}
                disabled={record.isPending}
                onPress={submit}
              />
            </View>
          )}
        </>
      )}
      {record.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("series.failed")}
        </Text>
      ) : null}
      <People show={show} />
    </Card>
  );
}

function NewShow() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [kind, setKind] = useState<ShowKind>("series");
  const [episodes, setEpisodes] = useState("");
  const [error, setError] = useState<{ field: "name" | "episodes"; error: ShowError } | null>(null);
  const create = useIdempotentMutation<Show, CreateShowRequest>(
    (body, idempotencyKey) => api.series.create(body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setName("");
        setEpisodes("");
        await client.invalidateQueries({ queryKey: SERIES_KEY });
      },
    },
  );
  const submit = () => {
    const parsed = parseShow(name, kind, episodes);
    if ("error" in parsed) {
      setError(parsed);
      return;
    }
    setError(null);
    create.mutate({
      name: parsed.name,
      kind,
      ...(parsed.episodes === undefined ? {} : { episodes: parsed.episodes }),
    });
  };
  const message = (field: "name" | "episodes") =>
    error?.field === field ? t(`series.errors.${error.error}`) : undefined;
  return (
    <Card className="gap-3">
      <Text variant="label">{t("series.new")}</Text>
      <View accessibilityRole="radiogroup" className="flex-row gap-2">
        {KINDS.map((option) => (
          <Pressable
            key={option}
            accessibilityRole="radio"
            accessibilityState={{ selected: kind === option }}
            accessibilityLabel={t(`series.kinds.${option}`)}
            onPress={() => {
              setKind(option);
            }}
            className={`rounded-full border px-3 py-1.5 ${
              kind === option ? "border-primary bg-primary/10" : "border-border"
            }`}
          >
            <Text>{t(`series.kinds.${option}`)}</Text>
          </Pressable>
        ))}
      </View>
      <Input
        label={t("series.name")}
        value={name}
        maxLength={500}
        error={message("name")}
        onChangeText={setName}
      />
      {kind === "series" ? (
        <Input
          label={t("series.episodes")}
          value={episodes}
          keyboardType="number-pad"
          error={message("episodes")}
          onChangeText={setEpisodes}
          onSubmitEditing={submit}
        />
      ) : null}
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("series.failed")}
        </Text>
      ) : null}
      <View className="self-start">
        <Button
          title={t("series.add")}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      </View>
    </Card>
  );
}

/** Series and films (PRD M3, AK5): progress by episode, friends' progress side by side. */
export function SeriesScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const shows = useQuery({ queryKey: SERIES_KEY, queryFn: () => api.series.list() });
  if (shows.isPending) return <Text tone="muted">{t("common.loading")}</Text>;
  if (shows.isError) {
    return (
      <EmptyState
        title={t("series.loadFailed")}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void shows.refetch();
          },
        }}
      />
    );
  }
  return (
    <View className="gap-3">
      {shows.data.length === 0 ? (
        <EmptyState title={t("series.empty")} description={t("series.emptyHint")} />
      ) : (
        shows.data.map((show) => <ShowCard key={show.tracker.item.id} show={show} />)
      )}
      <NewShow />
    </View>
  );
}
