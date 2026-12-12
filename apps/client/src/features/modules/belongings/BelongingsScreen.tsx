import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  Belonging,
  CreateBelongingRequest,
  Item,
  UpdateItemRequest,
} from "@secondbrain/api-types";
import { Button, Card, EmptyState, Input, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { BELONGINGS_KEY, byPlace, matching, parsePlace, places } from "./model";

function PlaceChips({ known, onPick }: { known: string[]; onPick: (place: string) => void }) {
  const { t } = useTranslation();
  if (known.length === 0) return null;
  return (
    <View className="flex-row flex-wrap gap-2">
      {known.map((place) => (
        <Pressable
          key={place}
          accessibilityRole="button"
          accessibilityLabel={t("belongings.usePlace", { place })}
          onPress={() => {
            onPick(place);
          }}
          className="rounded-full border border-border px-3 py-1"
        >
          <Text variant="meta">{place}</Text>
        </Pressable>
      ))}
    </View>
  );
}

function Thing({ belonging, known }: { belonging: Belonging; known: string[] }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const { item } = belonging;
  const [moving, setMoving] = useState(false);
  const [place, setPlace] = useState("");
  const [error, setError] = useState<"required" | "long" | null>(null);
  const move = useIdempotentMutation<Item, UpdateItemRequest>(
    (body, idempotencyKey) => api.items.update(item.id, body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setMoving(false);
        setPlace("");
        await client.invalidateQueries({ queryKey: BELONGINGS_KEY });
      },
    },
  );
  const submit = (raw: string) => {
    const parsed = parsePlace(raw);
    if ("error" in parsed) {
      setError(parsed.error);
      return;
    }
    setError(null);
    move.mutate({ description: parsed.place });
  };
  return (
    <View className="gap-2">
      <View className="flex-row flex-wrap items-center justify-between gap-2">
        <Text>{item.title}</Text>
        <Button
          title={moving ? t("belongings.cancel") : t("belongings.move")}
          variant="ghost"
          size="sm"
          accessibilityLabel={
            moving
              ? t("belongings.cancelMove", { name: item.title })
              : t("belongings.moveThing", { name: item.title })
          }
          onPress={() => {
            setMoving(!moving);
            setError(null);
          }}
        />
      </View>
      {moving ? (
        <View className="gap-2">
          <View className="flex-row items-end gap-2">
            <View className="flex-1">
              <Input
                label={t("belongings.newPlaceFor", { name: item.title })}
                value={place}
                maxLength={500}
                error={error === null ? undefined : t(`belongings.errors.${error}`)}
                onChangeText={setPlace}
                onSubmitEditing={() => {
                  submit(place);
                }}
              />
            </View>
            <Button
              title={t("belongings.save")}
              accessibilityLabel={t("belongings.saveMove", { name: item.title })}
              loading={move.isPending}
              disabled={move.isPending}
              onPress={() => {
                submit(place);
              }}
            />
          </View>
          <PlaceChips
            known={known.filter((p) => p !== belonging.place)}
            onPick={(picked) => {
              submit(picked);
            }}
          />
          {move.isError ? (
            <Text tone="danger" accessibilityRole="alert">
              {t("belongings.failed")}
            </Text>
          ) : null}
        </View>
      ) : null}
    </View>
  );
}

function NewThing({ known }: { known: string[] }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [place, setPlace] = useState("");
  const [error, setError] = useState<{ field: "name" | "place"; error: string } | null>(null);
  const create = useIdempotentMutation<Belonging, CreateBelongingRequest>(
    (body, idempotencyKey) => api.belongings.create(body, { idempotencyKey }),
    {
      onSuccess: async () => {
        setName("");
        await client.invalidateQueries({ queryKey: BELONGINGS_KEY });
      },
    },
  );
  const submit = () => {
    const trimmed = name.trim();
    if (trimmed === "") {
      setError({ field: "name", error: t("belongings.errors.name") });
      return;
    }
    const parsed = parsePlace(place);
    if ("error" in parsed) {
      setError({ field: "place", error: t(`belongings.errors.${parsed.error}`) });
      return;
    }
    setError(null);
    create.mutate({ name: trimmed, place: parsed.place });
  };
  return (
    <Card className="gap-3">
      <Text variant="small" weight={600}>
        {t("belongings.new")}
      </Text>
      <Input
        label={t("belongings.name")}
        value={name}
        maxLength={500}
        error={error?.field === "name" ? error.error : undefined}
        onChangeText={setName}
      />
      <Input
        label={t("belongings.place")}
        value={place}
        maxLength={500}
        error={error?.field === "place" ? error.error : undefined}
        onChangeText={setPlace}
        onSubmitEditing={submit}
      />
      <PlaceChips known={known} onPick={setPlace} />
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("belongings.failed")}
        </Text>
      ) : null}
      <View className="self-start">
        <Button
          title={t("belongings.add")}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      </View>
    </Card>
  );
}

/** Belongings (PRD M3): what is where at home, grouped by place, with a quick filter. */
export function BelongingsScreen() {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const [query, setQuery] = useState("");
  const list = useQuery({ queryKey: BELONGINGS_KEY, queryFn: () => api.belongings.list() });
  if (list.isPending) return <Text tone="muted">{t("common.loading")}</Text>;
  if (list.isError) {
    return (
      <EmptyState
        title={t("belongings.loadFailed")}
        action={{
          title: t("items.detail.retry"),
          onPress: () => {
            void list.refetch();
          },
        }}
      />
    );
  }
  const known = places(list.data);
  const shown = matching(list.data, query, i18n.language);
  return (
    <View className="gap-3">
      {list.data.length === 0 ? (
        <EmptyState title={t("belongings.empty")} description={t("belongings.emptyHint")} />
      ) : (
        <>
          <Input
            label={t("belongings.find")}
            value={query}
            onChangeText={setQuery}
            placeholder={t("belongings.findHint")}
          />
          {shown.length === 0 ? (
            <Text tone="muted">{t("belongings.noMatch")}</Text>
          ) : (
            byPlace(shown).map((group) => (
              <Card key={group.place} className="gap-2">
                <Text variant="meta" tone="muted">
                  {group.place === "" ? t("belongings.noPlace") : group.place}
                </Text>
                {group.things.map((belonging) => (
                  <Thing key={belonging.item.id} belonging={belonging} known={known} />
                ))}
              </Card>
            ))
          )}
        </>
      )}
      <NewThing known={known} />
    </View>
  );
}
