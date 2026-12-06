import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateTaskRequest, Task } from "@secondbrain/api-types";
import {
  Button,
  IconButton,
  InlineWarning,
  Input,
  Sheet,
  SplitLayout,
  Text,
} from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import { attachTags, TagSelect, useAttachWarning } from "@/lib/tags";
import { type Placement, TeamPlacementFields, teamField } from "@/lib/teams";

import {
  createRequest,
  subtaskTitles,
  type DraftErrors,
  draftErrors,
  emptyDraft,
  type TaskDraft,
} from "./model";
import { TaskFields } from "./TaskFields";

/** Creates a task. What was typed stays in the form if saving fails. */
export function TaskFormSheet({
  visible,
  onClose,
  onCreated,
}: {
  visible: boolean;
  onClose: () => void;
  onCreated: (task: Task) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [draft, setDraft] = useState<TaskDraft>(emptyDraft);
  const [placement, setPlacement] = useState<Placement>(null);
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const [subtasks, setSubtasks] = useState<string[]>([""]);
  // G2, UX2: shown when creating without a subtask, until one is written.
  const [subtaskMissing, setSubtaskMissing] = useState(false);
  const [errors, setErrors] = useState<DraftErrors>({});
  const [tagIds, setTagIds] = useState<string[]>([]);
  const warnUntagged = useAttachWarning();
  const create = useIdempotentMutation<Task, { body: CreateTaskRequest; tagIds: string[] }>(
    async ({ body, tagIds: chosen }, idempotencyKey) => {
      const created = await api.tasks.create(body, { idempotencyKey });
      warnUntagged(await attachTags(api, created.item.id, chosen, idempotencyKey));
      return created;
    },
    {
      onSuccess: async (task) => {
        setPlacement(null);
        await client.invalidateQueries({ queryKey: ["tasks"] });
        setDraft(emptyDraft);
        setSubtasks([""]);
        setSubtaskMissing(false);
        setTagIds([]);
        setErrors({});
        onCreated(task);
      },
    },
  );
  const submit = () => {
    const found = draftErrors(draft);
    setErrors(found);
    const missing = subtaskTitles(subtasks).length === 0;
    setSubtaskMissing(missing);
    if (Object.keys(found).length === 0 && !missing) {
      create.mutate({
        body: { ...createRequest(draft, subtasks), ...teamField(placement) },
        tagIds,
      });
    }
  };
  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("tasks.new")}
      closeLabel={t("tags.close")}
      size="wide"
      footer={
        <Button
          title={t("tasks.create")}
          loading={create.isPending}
          disabled={create.isPending}
          onPress={submit}
        />
      }
    >
      <View className="gap-3">
        <SplitLayout
          main={
            <>
              <TaskFields
                draft={draft}
                errors={errors}
                onChange={(changes) => {
                  setDraft((current) => ({ ...current, ...changes }));
                }}
              />
              <Text variant="label">{t("tasks.subtasks")}</Text>
              {subtasks.map((title, index) => (
                <View key={index} className="flex-row items-end gap-2">
                  <Input
                    className="flex-1"
                    label={t("tasks.subtaskNumber", { number: index + 1 })}
                    value={title}
                    maxLength={500}
                    onChangeText={(value) => {
                      if (value.trim() !== "") setSubtaskMissing(false);
                      setSubtasks((rows) => rows.map((row, at) => (at === index ? value : row)));
                    }}
                  />
                  <IconButton
                    icon="delete"
                    tone="danger"
                    label={t("tasks.remove")}
                    accessibilityLabel={t("tasks.removeNumber", { number: index + 1 })}
                    onPress={() => {
                      setSubtasks((rows) => rows.filter((_, at) => at !== index));
                    }}
                  />
                </View>
              ))}
              <View className="self-start">
                <IconButton
                  icon="add"
                  tone="primary"
                  label={t("tasks.addSubtask")}
                  onPress={() => {
                    setSubtasks((rows) => [...rows, ""]);
                  }}
                />
              </View>
              <InlineWarning visible={subtaskMissing} message={t("tasks.subtasksRequired")} />
            </>
          }
          aside={
            <>
              <TeamPlacementFields value={placement} me={me} onChange={setPlacement} />
              <TagSelect value={tagIds} onChange={setTagIds} />
            </>
          }
        />
        {create.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("tasks.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
