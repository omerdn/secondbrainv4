import type { Tag } from "@secondbrain/api-types";
import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import { IconButton, Input, TagChip, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { personalColor, useTagColors } from "./colors";

/** `ids` with `id` added, or removed if it was there. */
export function toggledTag(ids: readonly string[], id: string): string[] {
  return ids.includes(id) ? ids.filter((entry) => entry !== id) : [...ids, id];
}

/**
 * Tags chosen in a creation form before the item exists (PRD E8). A new tag can be made here
 * too and is chosen at once. The form attaches them after creating the item ({@link attachTags}).
 */
export function TagSelect({
  value,
  onChange,
}: {
  value: readonly string[];
  onChange: (ids: string[]) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list });
  const colorOf = useTagColors(tags.data);

  const create = useIdempotentMutation<Tag, string>(
    (tagName, idempotencyKey) => api.tags.create({ name: tagName }, { idempotencyKey }),
    {
      onMutate: () => {
        setError(null);
      },
      onSuccess: async (tag) => {
        setName("");
        onChange([...value, tag.id]);
        await client.invalidateQueries({ queryKey: ["tags"], exact: true });
      },
      onError: (err) => {
        setError(
          err instanceof ApiError && err.status === 409 ? t("tags.nameTaken") : t("tags.failed"),
        );
      },
    },
  );
  const trimmed = name.trim();

  return (
    <View className="gap-2">
      <Text variant="small" weight={600}>
        {t("nav.tags")}
      </Text>
      {tags.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : tags.isError ? (
        <Text tone="danger">{t("tags.loadFailed")}</Text>
      ) : tags.data.length === 0 ? (
        <Text variant="meta" tone="muted">
          {t("tags.noneYet")}
        </Text>
      ) : (
        <View className="flex-row flex-wrap gap-2">
          {tags.data.map((tag) => {
            const selected = value.includes(tag.id);
            return (
              <TagChip
                key={tag.id}
                label={tag.name}
                teamColor={colorOf(tag)}
                color={personalColor(tag)}
                selected={selected}
                onPress={() => {
                  onChange(toggledTag(value, tag.id));
                }}
              />
            );
          })}
        </View>
      )}
      <View className="flex-row items-end gap-2">
        <Input
          className="flex-1"
          label={t("tags.newTag")}
          value={name}
          onChangeText={setName}
          maxLength={50}
          autoCapitalize="none"
        />
        <IconButton
          icon="add"
          tone="primary"
          label={t("tags.add")}
          disabled={trimmed === "" || create.isPending}
          loading={create.isPending}
          onPress={() => {
            create.mutate(trimmed);
          }}
        />
      </View>
      {error !== null ? (
        <Text tone="danger" accessibilityRole="alert">
          {error}
        </Text>
      ) : null}
    </View>
  );
}
