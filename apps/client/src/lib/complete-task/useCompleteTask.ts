import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import { useToast } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { useDoneToast } from "./useDoneToast";

/**
 * Completes every open subtask of a task (PRD G3a) and offers "Geri al", which reopens only the
 * ones this call completed. The same key is safe to send again: each subtask has its own.
 */
export function useCompleteTask(): {
  complete: (id: string) => void;
  completing: boolean;
  /** Completing or taking it back. */
  busy: boolean;
} {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const toast = useToast();
  const done = useDoneToast();
  const refresh = (id: string) =>
    Promise.all(
      [["task", id], ["item", id], ["tasks"], ["board"], ["today"], ["goal"]].map((queryKey) =>
        client.invalidateQueries({ queryKey }),
      ),
    );
  const failed = (id: string, error: Error) => {
    const denied = error instanceof ApiError && error.status === 403;
    toast.show({ message: t(denied ? "tasks.notAllowed" : "tasks.saveFailed"), tone: "danger" });
    // Some of the subtasks may have changed before the failure.
    void refresh(id);
  };
  const undo = useIdempotentMutation<void, { id: string; subtasks: string[] }>(
    async ({ id, subtasks }, idempotencyKey) => {
      for (const subtask of subtasks) {
        await api.tasks.reopenSubtask(id, subtask, {
          idempotencyKey: `${idempotencyKey}-${subtask}`,
        });
      }
    },
    {
      onSuccess: (_, { id }) => refresh(id),
      onError: (error, { id }) => {
        failed(id, error);
      },
    },
  );
  const complete = useIdempotentMutation<{ title: string; subtasks: string[] }, string>(
    async (id, idempotencyKey) => {
      const task = await api.tasks.get(id);
      const subtasks = task.subtasks.filter((s) => s.done_at === null).map((s) => s.id);
      for (const subtask of subtasks) {
        await api.tasks.completeSubtask(id, subtask, {
          idempotencyKey: `${idempotencyKey}-${subtask}`,
        });
      }
      return { title: task.item.title, subtasks };
    },
    {
      onSuccess: async ({ title, subtasks }, id) => {
        if (subtasks.length === 0) {
          toast.show({ message: t("tasks.alreadyDone", { title }) });
          return;
        }
        done(t("tasks.completed", { title }), () => {
          undo.mutate({ id, subtasks });
        });
        await refresh(id);
      },
      onError: (error, id) => {
        failed(id, error);
      },
    },
  );
  return {
    complete: (id) => {
      if (!complete.isPending) complete.mutate(id);
    },
    completing: complete.isPending,
    busy: complete.isPending || undo.isPending,
  };
}
