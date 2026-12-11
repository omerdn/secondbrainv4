import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateTaskRequest, Task } from "@secondbrain/api-types";
import { IconButton, InlineWarning, Input, Sheet, SplitLayout, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import {
  type CreationExtras,
  emptyExtras,
  MembersField,
  PagesField,
  useShareAfterCreate,
} from "@/lib/creation";
import { attachTags, TagSelect, useAttachWarning } from "@/lib/tags";
import { type Placement, TeamPlacementFields, teamField } from "@/lib/teams";
import {
  firstInvalid,
  useWizard,
  WizardFooter,
  WizardProgress,
  type WizardStep,
} from "@/lib/wizard";

import {
  createRequest,
  subtaskTitles,
  type DraftErrors,
  draftErrors,
  emptyDraft,
  type TaskDraft,
} from "./model";
import { TaskFields } from "./TaskFields";

/**
 * Creates a task step by step (PRD UX11): title and description, subtasks, pages to link
 * (optional), then dates, tags, team and members, and a summary where everything stays
 * editable. What was typed stays in the form if saving fails.
 */
export function TaskFormSheet({
  visible,
  onClose,
  onCreated,
  initialTitle,
}: {
  visible: boolean;
  onClose: () => void;
  onCreated: (task: Task) => void;
  /** Quick add on Today (PRD H7): the typed text becomes the title; nothing is parsed. */
  initialTitle?: string;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [draft, setDraft] = useState<TaskDraft>(emptyDraft);
  const [placement, setPlacement] = useState<Placement>(null);
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const [subtasks, setSubtasks] = useState<string[]>([""]);
  // G2, UX2: shown when going on without a subtask, until one is written.
  const [subtaskMissing, setSubtaskMissing] = useState(false);
  const [errors, setErrors] = useState<DraftErrors>({});
  const [tagIds, setTagIds] = useState<string[]>([]);
  const [extras, setExtras] = useState<CreationExtras>(() => emptyExtras("assignee"));
  const warnUntagged = useAttachWarning();
  const { share, dialog } = useShareAfterCreate();
  const changeDraft = (changes: Partial<TaskDraft>) => {
    setDraft((current) => ({ ...current, ...changes }));
  };
  const checkText = () => {
    const found = draftErrors(draft);
    setErrors((current) => ({ ...current, title: found.title }));
    return found.title === undefined;
  };
  const checkSubtasks = () => {
    const missing = subtaskTitles(subtasks).length === 0;
    setSubtaskMissing(missing);
    return !missing;
  };
  const checkDates = () => {
    const found = draftErrors(draft);
    setErrors((current) => ({ ...current, startDate: found.startDate, dueDate: found.dueDate }));
    return found.startDate === undefined && found.dueDate === undefined;
  };
  const steps: WizardStep[] = [
    { key: "text", title: t("tasks.steps.text"), validate: checkText },
    { key: "subtasks", title: t("tasks.steps.subtasks"), validate: checkSubtasks },
    { key: "pages", title: t("tasks.steps.pages"), optional: true },
    { key: "details", title: t("tasks.steps.details"), validate: checkDates },
    { key: "summary", title: t("tasks.steps.summary") },
  ];
  const wizard = useWizard(steps);
  useEffect(() => {
    if (visible && initialTitle !== undefined && initialTitle.length > 0) {
      setDraft((current) => ({ ...current, title: initialTitle }));
    }
  }, [visible, initialTitle]);
  const reset = () => {
    setPlacement(null);
    setDraft(emptyDraft);
    setSubtasks([""]);
    setSubtaskMissing(false);
    setTagIds([]);
    setErrors({});
    setExtras(emptyExtras("assignee"));
    wizard.reset();
  };
  const create = useIdempotentMutation<
    { task: Task; key: string },
    { body: CreateTaskRequest; tagIds: string[] }
  >(
    async ({ body, tagIds: chosen }, idempotencyKey) => {
      const created = await api.tasks.create(body, { idempotencyKey });
      warnUntagged(await attachTags(api, created.item.id, chosen, idempotencyKey));
      return { task: created, key: idempotencyKey };
    },
    {
      onSuccess: async ({ task, key }) => {
        await client.invalidateQueries({ queryKey: ["tasks"] });
        share(task.item.id, extras, key, () => {
          reset();
          onCreated(task);
        });
      },
    },
  );
  const submit = () => {
    const invalid = firstInvalid(steps);
    if (invalid !== null) {
      wizard.goTo(invalid);
      return;
    }
    create.mutate({
      body: { ...createRequest(draft, subtasks), ...teamField(placement) },
      tagIds,
    });
  };

  const textSection = (
    <TaskFields parts="text" draft={draft} errors={errors} onChange={changeDraft} />
  );
  const subtasksSection = (
    <View className="gap-3">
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
    </View>
  );
  const pagesSection = (
    <PagesField
      me={me}
      value={extras.pages}
      onChange={(pages) => {
        setExtras((current) => ({ ...current, pages }));
      }}
    />
  );
  const datesSection = (
    <TaskFields parts="dates" draft={draft} errors={errors} onChange={changeDraft} />
  );
  const peopleSection = (
    <>
      <TeamPlacementFields value={placement} me={me} onChange={setPlacement} />
      <TagSelect value={tagIds} onChange={setTagIds} />
      <MembersField
        kind="task"
        value={extras}
        onChange={(changes) => {
          setExtras((current) => ({ ...current, ...changes }));
        }}
      />
    </>
  );
  const body = (() => {
    switch (wizard.step?.key) {
      case "text":
        return textSection;
      case "subtasks":
        return subtasksSection;
      case "pages":
        return pagesSection;
      case "details":
        return (
          <View className="gap-3">
            {datesSection}
            {peopleSection}
          </View>
        );
      default:
        return (
          <SplitLayout
            main={
              <>
                {textSection}
                <Text variant="label">{t("tasks.subtasks")}</Text>
                {subtasksSection}
                {datesSection}
              </>
            }
            aside={
              <>
                {peopleSection}
                <Text variant="label">{t("tasks.steps.pages")}</Text>
                {pagesSection}
              </>
            }
          />
        );
    }
  })();
  return (
    <>
      <Sheet
        visible={visible}
        onClose={onClose}
        title={t("tasks.new")}
        closeLabel={t("tags.close")}
        size="wide"
        footer={
          <WizardFooter
            wizard={wizard}
            finishLabel={t("tasks.create")}
            busy={create.isPending}
            onFinish={submit}
          />
        }
      >
        <View className="gap-4">
          <WizardProgress index={wizard.index} steps={steps} />
          {body}
          {create.isError ? (
            <Text tone="danger" accessibilityRole="alert">
              {t("tasks.saveFailed")}
            </Text>
          ) : null}
        </View>
      </Sheet>
      {dialog}
    </>
  );
}
