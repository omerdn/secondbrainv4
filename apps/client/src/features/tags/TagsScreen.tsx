import type { Tag } from "@secondbrain/api-types";
import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import { Button, Card, EmptyState, IconButton, Input, TagChip, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { Screen } from "@/features/shell";
import { personalColor, TAG_COLORS, useTagColors } from "@/lib/tags";

import { SortableTags } from "./SortableTags";
import { TAG_ORDER_KEY, useTagOrderMode } from "./TagOrderSetting";

/** The color swatches of a personal tag, plus "no color". */
function ColorChoice({
  value,
  onChange,
}: {
  value: string | null;
  onChange: (color: string | null) => void;
}) {
  const { t } = useTranslation();
  return (
    <View className="flex-row flex-wrap items-center gap-2">
      <Text variant="caption" tone="muted">
        {t("tags.color")}
      </Text>
      <Pressable
        accessibilityRole="radio"
        accessibilityLabel={t("tags.noColor")}
        accessibilityState={{ selected: value === null }}
        onPress={() => {
          onChange(null);
        }}
        className={
          value === null
            ? "h-6 w-6 rounded-full border-2 border-foreground"
            : "h-6 w-6 rounded-full border border-border"
        }
      />
      {TAG_COLORS.map((color) => (
        <Pressable
          key={color}
          accessibilityRole="radio"
          accessibilityLabel={t("tags.colorOption", { color })}
          accessibilityState={{ selected: value === color }}
          onPress={() => {
            onChange(color);
          }}
          className={
            value === color
              ? "h-6 w-6 rounded-full border-2 border-foreground"
              : "h-6 w-6 rounded-full"
          }
          style={{ backgroundColor: color }}
        />
      ))}
    </View>
  );
}

const errorText = (err: unknown, t: (key: "tags.nameTaken" | "tags.failed") => string) =>
  err instanceof ApiError && err.status === 409 ? t("tags.nameTaken") : t("tags.failed");

/** Creates a personal tag (E1, E4). */
function NewTag() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [color, setColor] = useState<string | null>(null);
  const create = useIdempotentMutation<Tag, { name: string; color: string | null }>(
    (body, idempotencyKey) =>
      api.tags.create(
        body.color === null ? { name: body.name } : { name: body.name, color: body.color },
        { idempotencyKey },
      ),
    {
      onSuccess: async () => {
        setName("");
        setColor(null);
        await client.invalidateQueries({ queryKey: ["tags"], exact: true });
      },
    },
  );
  const trimmed = name.trim();
  return (
    <Card className="gap-3">
      <Input
        label={t("tags.newTag")}
        value={name}
        onChangeText={setName}
        maxLength={50}
        autoCapitalize="none"
      />
      <ColorChoice value={color} onChange={setColor} />
      <View className="self-start">
        <Button
          title={t("tags.createTag")}
          disabled={trimmed === "" || create.isPending}
          loading={create.isPending}
          onPress={() => {
            create.mutate({ name: trimmed, color });
          }}
        />
      </View>
      {create.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {errorText(create.error, t)}
        </Text>
      ) : null}
    </Card>
  );
}

/** One personal tag: rename, recolor, delete after confirming (E4). */
function PersonalTagRow({ tag }: { tag: Tag }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [name, setName] = useState(tag.name);
  const [color, setColor] = useState<string | null>(tag.color);
  const refresh = async () => {
    // Items show their tags; a renamed or deleted tag must not linger there.
    await Promise.all([
      client.invalidateQueries({ queryKey: ["tags"] }),
      client.invalidateQueries({ queryKey: ["item"] }),
      client.invalidateQueries({ queryKey: ["task"] }),
    ]);
  };
  const save = useIdempotentMutation<Tag, { name: string; color: string | null }>(
    (body, idempotencyKey) =>
      // An empty color clears it on the server.
      api.tags.update(tag.id, { name: body.name, color: body.color ?? "" }, { idempotencyKey }),
    {
      onSuccess: async () => {
        setEditing(false);
        await refresh();
      },
    },
  );
  const remove = useIdempotentMutation<void, void>(
    (_none, idempotencyKey) => api.tags.remove(tag.id, { idempotencyKey }),
    { onSuccess: refresh },
  );
  const trimmed = name.trim();

  if (editing) {
    return (
      <Card className="gap-3">
        <Input
          label={t("tags.name")}
          value={name}
          onChangeText={setName}
          maxLength={50}
          autoCapitalize="none"
        />
        <ColorChoice value={color} onChange={setColor} />
        <View className="flex-row flex-wrap gap-2">
          <Button
            title={t("tags.save")}
            size="sm"
            disabled={trimmed === "" || save.isPending}
            loading={save.isPending}
            onPress={() => {
              save.mutate({ name: trimmed, color });
            }}
          />
          <IconButton
            icon="close"
            label={t("tags.cancel")}
            onPress={() => {
              setName(tag.name);
              setColor(tag.color);
              save.reset();
              setEditing(false);
            }}
          />
        </View>
        {save.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {errorText(save.error, t)}
          </Text>
        ) : null}
      </Card>
    );
  }
  return (
    <View className="flex-row flex-wrap items-center gap-2">
      <View className="flex-1">
        <TagChip label={tag.name} color={personalColor(tag)} />
      </View>
      <IconButton
        icon="edit"
        label={t("tags.editTag")}
        accessibilityLabel={t("tags.editOf", { name: tag.name })}
        onPress={() => {
          setName(tag.name);
          setColor(tag.color);
          setEditing(true);
        }}
      />
      {confirming ? (
        <>
          <Button
            title={t("tags.confirmDelete")}
            size="sm"
            variant="danger"
            loading={remove.isPending}
            onPress={() => {
              remove.mutate();
            }}
          />
          <IconButton
            icon="close"
            label={t("tags.cancel")}
            onPress={() => {
              setConfirming(false);
            }}
          />
        </>
      ) : (
        <IconButton
          icon="delete"
          tone="danger"
          label={t("tags.delete")}
          accessibilityLabel={t("tags.deleteOf", { name: tag.name })}
          onPress={() => {
            setConfirming(true);
          }}
        />
      )}
      {remove.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("tags.failed")}
        </Text>
      ) : null}
    </View>
  );
}

/**
 * Tag management (PRD E4): personal tags are created, renamed, recolored and deleted here. Team
 * tags are listed in their team's style and managed in the team's settings, where the role's
 * "manage tags" right is checked (TK3, TK5). Filtering by tag lives in the top strip (E5, E6).
 */
export function TagsScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const client = useQueryClient();
  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list });
  const colorOf = useTagColors(tags.data);
  const custom = useTagOrderMode() === "custom";
  // The new order shows at once; a failed save brings back the server's (E5a, T7.6.12).
  const reorder = useIdempotentMutation<unknown, string[]>(
    (ids, idempotencyKey) =>
      api.tags.setOrder({ mode: "custom", tag_ids: ids }, { idempotencyKey }),
    {
      onMutate: (ids) => {
        client.setQueryData<Tag[]>(["tags"], (current) =>
          current === undefined
            ? current
            : ids.flatMap((id) => current.filter((tag) => tag.id === id)),
        );
      },
      onSuccess: (order) => {
        client.setQueryData(TAG_ORDER_KEY, order);
      },
      onError: async () => {
        await client.invalidateQueries({ queryKey: ["tags"], exact: true });
      },
    },
  );
  const row = (tag: Tag) =>
    tag.team_id === null ? (
      <PersonalTagRow tag={tag} />
    ) : (
      <View className="flex-row flex-wrap items-center gap-2">
        <View className="flex-1">
          <TagChip label={tag.name} teamColor={colorOf(tag)} />
        </View>
        <Button
          title={t("tags.manageInTeam")}
          size="sm"
          variant="ghost"
          accessibilityLabel={t("tags.manageInTeamOf", { name: tag.name })}
          onPress={() => {
            const href = `/teams/${encodeURIComponent(tag.team_id ?? "")}` as Href;
            router.push(href);
          }}
        />
      </View>
    );

  return (
    <Screen title={t("nav.tags")}>
      <View className="gap-4">
        <Text tone="muted">{t("tags.manageHint")}</Text>
        <NewTag />
        {tags.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : tags.isError ? (
          <EmptyState
            title={t("tags.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void tags.refetch();
              },
            }}
          />
        ) : tags.data.length === 0 ? (
          <EmptyState title={t("tags.emptyTitle")} description={t("tags.emptyHint")} />
        ) : (
          // One list for both kinds; team tags stand apart by style, not by list (E3).
          <Card className="gap-3">
            <Text variant="caption" tone="muted">
              {custom ? t("tags.customOrderHint") : t("tags.recentOrderHint")}
            </Text>
            {custom ? (
              <SortableTags
                items={tags.data}
                onReorder={(ids) => {
                  reorder.mutate(ids);
                }}
                renderRow={row}
              />
            ) : (
              tags.data.map((tag) => <View key={tag.id}>{row(tag)}</View>)
            )}
            {reorder.isError ? (
              <Text tone="danger" accessibilityRole="alert">
                {t("tags.failed")}
              </Text>
            ) : null}
          </Card>
        )}
      </View>
    </Screen>
  );
}
