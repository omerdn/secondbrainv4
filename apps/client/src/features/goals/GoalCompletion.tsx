import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Goal } from "@secondbrain/api-types";
import { Button, Icon, Text, themes, useScheme, useToast } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useDoneToast } from "@/lib/complete-task";
import { formatInstantDay, useDateFormat } from "@/lib/dates";
import { useItemPermissions } from "@/lib/items";

/**
 * Marks a goal done by hand or opens it again (PRD D11): only for its owner and assignees, and
 * never by itself. Completing offers "Geri al" like any other completion.
 */
export function GoalCompletion({ goal }: { goal: Goal }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const toast = useToast();
  const done = useDoneToast();
  const format = useDateFormat();
  const c = themes[useScheme()];
  const { item, completed_at: completedAt } = goal;
  const canEdit = useItemPermissions(item.id)?.includes("edit") ?? false;
  const editable = canEdit && item.deleted_at === null && item.archived_at === null;
  const save = useIdempotentMutation<Goal, boolean>(
    (completed, idempotencyKey) =>
      completed
        ? api.goals.complete(item.id, { idempotencyKey })
        : api.goals.reopen(item.id, { idempotencyKey }),
    {
      onSuccess: async (next, completed) => {
        client.setQueryData(["goal", item.id], next);
        if (completed) {
          done(t("goals.completion.completed", { title: item.title }), () => {
            save.mutate(false);
          });
        }
        await Promise.all(
          [["goals"], ["goal", item.id], ["item", item.id], ["today"]].map((queryKey) =>
            client.invalidateQueries({ queryKey }),
          ),
        );
      },
      onError: (error) => {
        const denied = error instanceof ApiError && error.status === 403;
        toast.show({
          message: t(denied ? "goals.completion.notAllowed" : "goals.saveFailed"),
          tone: "danger",
        });
      },
    },
  );
  if (completedAt === null && !editable) {
    return null;
  }
  return (
    <View className="flex-row flex-wrap items-center" style={{ gap: 12, marginTop: 8 }}>
      {completedAt === null ? (
        <Button
          title={t("goals.completion.complete")}
          variant="soft"
          size="dense"
          leading={<Icon icon="confirm" size={16} color={c["primary-ink"]} />}
          loading={save.isPending}
          disabled={save.isPending}
          onPress={() => {
            save.mutate(true);
          }}
        />
      ) : (
        <>
          <Text weight={600} tone="primary" className="flex-1">
            {t("goals.completion.on", {
              date: formatInstantDay(completedAt, format),
            })}
          </Text>
          {editable ? (
            <Button
              title={t("goals.completion.reopen")}
              variant="secondary"
              size="dense"
              loading={save.isPending}
              disabled={save.isPending}
              onPress={() => {
                save.mutate(false);
              }}
            />
          ) : null}
        </>
      )}
    </View>
  );
}
