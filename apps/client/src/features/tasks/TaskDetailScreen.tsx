import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Task } from "@secondbrain/api-types";
import {
  Badge,
  Button,
  Card,
  EmptyState,
  Icon,
  SplitLayout,
  Text,
  themes,
  useScheme,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { Screen } from "@/features/shell";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { ItemLinksCard } from "@/lib/links";
import { ItemTagsCard } from "@/lib/tags";

import {
  datesPatch,
  daysLate,
  type DraftErrors,
  draftErrors,
  draftOf,
  itemPatch,
  type TaskDraft,
} from "./model";
import { SubtaskList } from "./SubtaskList";
import { TaskFields } from "./TaskFields";

function TaskEditor({ task }: { task: Task }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const c = themes[useScheme()];
  const router = useRouter();
  const id = task.item.id;
  const [draft, setDraft] = useState<TaskDraft>(() => draftOf(task));
  const [errors, setErrors] = useState<DraftErrors>({});
  // "Bugüne taşı" changes the dates from outside the form: they come in, unsaved text stays.
  const [dates, setDates] = useState({ start: task.start_date, due: task.due_date });
  if (dates.start !== task.start_date || dates.due !== task.due_date) {
    setDates({ start: task.start_date, due: task.due_date });
    setDraft((current) => ({
      ...current,
      startDate: task.start_date ?? "",
      dueDate: task.due_date ?? "",
    }));
  }
  const readOnly = task.item.deleted_at !== null;
  const done = task.subtasks.filter((subtask) => subtask.done_at !== null).length;
  const late = daysLate(task, todayIn(deviceTimeZone()));
  const save = useIdempotentMutation<void, TaskDraft>(
    async (next, idempotencyKey) => {
      const fields = itemPatch(task, next);
      const dates = datesPatch(task, next);
      if (fields !== null) {
        await api.items.update(id, fields, { idempotencyKey: `${idempotencyKey}-item` });
      }
      if (dates !== null) {
        await api.tasks.update(id, dates, { idempotencyKey: `${idempotencyKey}-dates` });
      }
    },
    {
      onSuccess: async () => {
        await Promise.all([
          client.invalidateQueries({ queryKey: ["task", id] }),
          client.invalidateQueries({ queryKey: ["item", id] }),
          client.invalidateQueries({ queryKey: ["tasks"] }),
        ]);
      },
    },
  );
  const dirty = itemPatch(task, draft) !== null || datesPatch(task, draft) !== null;

  return (
    <SplitLayout
      main={
        <>
          {late === null ? null : (
            <Badge tone="danger" label={t("tasks.wasDue", { count: late })} />
          )}
          <Card className="gap-3">
            <TaskFields
              draft={draft}
              errors={errors}
              onChange={(changes) => {
                setDraft((current) => ({ ...current, ...changes }));
              }}
            />
            {save.isError ? (
              <Text tone="danger" accessibilityRole="alert">
                {t("tasks.saveFailed")}
              </Text>
            ) : null}
            {readOnly ? null : (
              <Button
                title={t("tasks.save")}
                loading={save.isPending}
                disabled={save.isPending || !dirty}
                onPress={() => {
                  const found = draftErrors(draft);
                  setErrors(found);
                  if (Object.keys(found).length === 0) {
                    save.mutate(draft);
                  }
                }}
              />
            )}
          </Card>
          <Card className="gap-3">
            <View className="flex-row items-center" style={{ gap: 10 }}>
              <Text weight={700}>{t("tasks.subtasks")}</Text>
              <Text variant="meta" weight={400} tone="muted" numeric>
                {`${String(done)} / ${String(task.subtasks.length)}`}
              </Text>
              <View
                aria-hidden
                style={{
                  flex: 1,
                  height: 4,
                  borderRadius: 999,
                  backgroundColor: c["segmented-bg"],
                }}
              >
                <View
                  style={{
                    height: 4,
                    width: `${Math.round((done / Math.max(1, task.subtasks.length)) * 100)}%`,
                    borderRadius: 999,
                    backgroundColor: c.primary,
                  }}
                />
              </View>
            </View>
            <SubtaskList taskId={id} subtasks={task.subtasks} readOnly={readOnly} />
          </Card>
        </>
      }
      aside={
        <>
          <ItemTagsCard itemId={id} readOnly={readOnly} initial={task.tags} />
          <ItemLinksCard itemId={id} kind="task" readOnly={readOnly} />
          {readOnly ? null : (
            <Button
              title={t("tasks.startSession")}
              variant="secondary"
              leading={<Icon icon="start" size={14} color={c.ink} />}
              onPress={() => {
                const href = `/session?personal=1&item=${encodeURIComponent(id)}` as Href;
                router.push(href);
              }}
            />
          )}
        </>
      }
    />
  );
}

/** A task and everything editable on it (PRD G1, G2). */
export function TaskDetailScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const task = useQuery({ queryKey: ["task", id], queryFn: () => api.tasks.get(id) });
  if (task.isPending) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  if (task.isError) {
    const notFound = task.error instanceof ApiError && task.error.status === 404;
    return (
      <Screen title={t("nav.tasks")}>
        {notFound ? (
          <EmptyState
            title={t("items.detail.notFound")}
            description={t("items.detail.notFoundHint")}
          />
        ) : (
          <EmptyState
            title={t("tasks.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void task.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }
  return (
    <Screen title={task.data.item.title} item={task.data.item.id}>
      <TaskEditor task={task.data} />
    </Screen>
  );
}
