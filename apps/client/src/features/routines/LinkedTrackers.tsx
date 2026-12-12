import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item, LinkedTracker, Routine } from "@secondbrain/api-types";
import { Button, Card, cx, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

function Check({
  label,
  checked,
  onPress,
}: {
  label: string;
  checked: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="checkbox"
      accessibilityLabel={label}
      aria-checked={checked}
      onPress={onPress}
      className="min-h-10 flex-row items-center gap-2 rounded-md px-1 py-1.5 active:opacity-70"
    >
      <View
        className={cx(
          "h-5 w-5 items-center justify-center rounded-sm border",
          checked ? "border-primary bg-primary" : "border-border",
        )}
      >
        {checked ? <Text variant="meta">✓</Text> : null}
      </View>
      <Text className="flex-1" numberOfLines={1}>
        {label}
      </Text>
    </Pressable>
  );
}

/** Trackers `me` owns personally: the only ones a routine of theirs can write to (R14). */
export function ownTrackers(items: readonly Item[], me: string | null): Item[] {
  return items.filter(
    (item) => item.deleted_at === null && item.owner.type === "user" && item.owner.user_id === me,
  );
}

/**
 * "Takibe işle" (PRD R14): off, or the trackers each completion writes to. Only the person's own
 * trackers are offered; the server also checks that the members are the same.
 */
export function LinkedTrackersField({
  me,
  value,
  onChange,
}: {
  me: string | null;
  /** `null` while "Takibe işle" is off. */
  value: string[] | null;
  onChange: (next: string[] | null) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const trackers = useQuery({
    queryKey: ["trackers"],
    queryFn: () => api.items.filter({ kinds: ["tracker"] }, { limit: 200 }),
    enabled: value !== null,
  });
  const mine = trackers.isSuccess ? ownTrackers(trackers.data.items, me) : [];
  return (
    <View className="gap-1">
      <Check
        label={t("routines.linked.toggle")}
        checked={value !== null}
        onPress={() => {
          onChange(value === null ? [] : null);
        }}
      />
      {value === null ? null : (
        <View className="gap-1 pl-7">
          <Text variant="meta" tone="muted">
            {t("routines.linked.hint")}
          </Text>
          {trackers.isPending ? (
            <Text tone="muted">{t("common.loading")}</Text>
          ) : trackers.isError ? (
            <Text tone="danger">{t("routines.linked.loadFailed")}</Text>
          ) : mine.length === 0 ? (
            <Text tone="muted">{t("routines.linked.none")}</Text>
          ) : (
            mine.map((item) => {
              const checked = value.includes(item.id);
              return (
                <Check
                  key={item.id}
                  label={item.title}
                  checked={checked}
                  onPress={() => {
                    onChange(checked ? value.filter((id) => id !== item.id) : [...value, item.id]);
                  }}
                />
              );
            })
          )}
        </View>
      )}
    </View>
  );
}

/** Why the server refused a link (R14), in words. */
export function linkError(error: unknown): "rules" | "failed" {
  return error instanceof ApiError && error.status === 422 ? "rules" : "failed";
}

/** The routine's linked trackers on its page; its owner changes them here (PRD R14). */
export function LinkedTrackersCard({ routine, me }: { routine: Routine; me: string | null }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const id = routine.item.id;
  const isOwner = routine.item.owner.type === "user" && routine.item.owner.user_id === me;
  const linked = useQuery({
    queryKey: ["routine", id, "trackers"],
    queryFn: () => api.routines.trackers(id),
  });
  const [editing, setEditing] = useState<string[] | null>(null);
  const save = useIdempotentMutation<LinkedTracker[], string[]>(
    (trackerIds, idempotencyKey) =>
      api.routines.setTrackers(id, { tracker_ids: trackerIds }, { idempotencyKey }),
    {
      onSuccess: async () => {
        setEditing(null);
        await client.invalidateQueries({ queryKey: ["routine", id] });
      },
    },
  );
  const live = routine.item.deleted_at === null;
  return (
    <Card className="gap-2">
      <Text variant="small" weight={600}>
        {t("routines.linked.title")}
      </Text>
      {editing !== null ? (
        <>
          <LinkedTrackersField
            me={me}
            value={editing}
            onChange={(next) => {
              setEditing(next ?? []);
            }}
          />
          {save.isError ? (
            <Text tone="danger" accessibilityRole="alert">
              {t(`routines.linked.${linkError(save.error)}`)}
            </Text>
          ) : null}
          <View className="flex-row gap-2">
            <Button
              title={t("routines.linked.save")}
              size="sm"
              loading={save.isPending}
              disabled={save.isPending}
              onPress={() => {
                save.mutate(editing);
              }}
            />
            <Button
              title={t("routines.linked.cancel")}
              size="sm"
              variant="secondary"
              onPress={() => {
                save.reset();
                setEditing(null);
              }}
            />
          </View>
        </>
      ) : linked.isSuccess ? (
        <>
          {linked.data.length === 0 ? (
            <Text tone="muted">{t("routines.linked.empty")}</Text>
          ) : (
            linked.data.map((tracker) => (
              <Text key={tracker.item.id}>
                {t("routines.amounts.field", { title: tracker.item.title, unit: tracker.unit })}
              </Text>
            ))
          )}
          {isOwner && live ? (
            <Button
              title={t("routines.linked.edit")}
              size="sm"
              variant="secondary"
              className="self-start"
              onPress={() => {
                setEditing(linked.data.map((tracker) => tracker.item.id));
              }}
            />
          ) : null}
        </>
      ) : linked.isError ? (
        <Text tone="danger">{t("routines.linked.loadFailed")}</Text>
      ) : (
        <Text tone="muted">{t("common.loading")}</Text>
      )}
    </Card>
  );
}
