import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Task } from "@secondbrain/api-types";
import { Button, Icon, themes, useScheme, useToast } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useCompleteTask } from "@/lib/complete-task";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { isOwnerOnly, useItemPermissions } from "@/lib/items";

import { moveToToday } from "./model";

/**
 * The bottom bar of a task's panel (design "Görev detayı"): to the trash, where it can be restored
 * for 30 days (V6), "due today" and completing all of it (G3a). Nothing is asked first: all are easy to take back.
 */
export function TaskDetailActions({ id, onTrashed }: { id: string; onTrashed: () => void }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const api = useApi();
  const client = useQueryClient();
  const toast = useToast();
  const completion = useCompleteTask();
  const permissions = useItemPermissions(id);
  const task = useQuery({ queryKey: ["task", id], queryFn: () => api.tasks.get(id) });
  const refresh = () =>
    Promise.all(
      [["task", id], ["item", id], ["tasks"], ["board"], ["today"]].map((queryKey) =>
        client.invalidateQueries({ queryKey }),
      ),
    );
  const restore = useIdempotentMutation<unknown, string>(
    (taskId, idempotencyKey) => api.items.restore(taskId, { idempotencyKey }),
    { onSuccess: refresh, onError: () => failed(new Error("restore")) },
  );
  const failed = (error: Error) => {
    toast.show({
      message: t(isOwnerOnly(error) ? "tasks.notAllowed" : "tasks.saveFailed"),
      tone: "danger",
    });
  };
  const trash = useIdempotentMutation<unknown, string>(
    (taskId, idempotencyKey) => api.items.trash(taskId, { idempotencyKey }),
    {
      onSuccess: async () => {
        onTrashed();
        toast.show({
          message: t("tasks.trashed", { title: task.data?.item.title ?? "" }),
          action: {
            label: t("tasks.undo"),
            onPress: () => {
              restore.mutate(id);
            },
          },
        });
        await refresh();
      },
      onError: failed,
    },
  );
  const move = useIdempotentMutation<Task, NonNullable<ReturnType<typeof moveToToday>>>(
    (dates, idempotencyKey) => api.tasks.update(id, dates, { idempotencyKey }),
    { onSuccess: refresh, onError: failed },
  );
  // V6: only the owner may delete.
  const canTrash = permissions?.includes("delete") === true;
  if (!task.isSuccess || task.data.item.deleted_at !== null) return null;
  const toToday = moveToToday(task.data, todayIn(deviceTimeZone()));
  const unfinished = task.data.subtasks.some((subtask) => subtask.done_at === null);
  if (toToday === null && !canTrash && !unfinished) return null;
  const busy = trash.isPending || move.isPending || completion.busy;
  return (
    <View className="flex-1 flex-row items-center justify-between gap-2">
      {canTrash ? (
        <Button
          title={t("tasks.trash")}
          variant="dangerQuiet"
          leading={<Icon icon="delete" size={16} color={c["danger-ink"]} />}
          disabled={busy}
          onPress={() => {
            trash.mutate(id);
          }}
        />
      ) : (
        <View />
      )}
      <View className="flex-row flex-wrap justify-end gap-2" style={{ flexShrink: 1 }}>
        {toToday === null ? null : (
          <Button
            title={t("tasks.toToday")}
            variant="secondary"
            loading={move.isPending}
            disabled={busy}
            onPress={() => {
              move.mutate(toToday);
            }}
          />
        )}
        {unfinished ? (
          <Button
            title={t("tasks.complete")}
            loading={completion.completing}
            disabled={busy}
            onPress={() => {
              completion.complete(id);
            }}
          />
        ) : null}
      </View>
    </View>
  );
}
