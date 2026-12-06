import { FieldRow, Input } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { DateField } from "@/lib/dates";

import type { DraftErrors, DraftField, TaskDraft } from "./model";

/**
 * Title, description and dates (PRD G1), shared by the create form and the detail screen. The
 * step-by-step creation shows the text and the dates on different steps (UX11).
 */
export function TaskFields({
  draft,
  errors,
  onChange,
  parts = "all",
}: {
  draft: TaskDraft;
  errors: DraftErrors;
  onChange: (changes: Partial<TaskDraft>) => void;
  parts?: "all" | "text" | "dates";
}) {
  const { t } = useTranslation();
  const errorOf = (field: DraftField) => {
    const error = errors[field];
    return error === undefined ? undefined : t(`tasks.errors.${error}`);
  };
  return (
    <View className="gap-3">
      {parts !== "dates" ? (
        <>
          <Input
            label={t("tasks.fields.title")}
            value={draft.title}
            maxLength={500}
            error={errorOf("title")}
            onChangeText={(title) => {
              onChange({ title });
            }}
          />
          <Input
            label={t("tasks.fields.description")}
            value={draft.description}
            multiline
            onChangeText={(description) => {
              onChange({ description });
            }}
          />
        </>
      ) : null}
      {parts !== "text" ? (
        <FieldRow>
          <DateField
            label={t("tasks.fields.startDate")}
            value={draft.startDate}
            error={errorOf("startDate")}
            onChange={(startDate) => {
              onChange({ startDate });
            }}
          />
          <DateField
            label={t("tasks.fields.dueDate")}
            value={draft.dueDate}
            error={errorOf("dueDate")}
            onChange={(dueDate) => {
              onChange({ dueDate });
            }}
          />
        </FieldRow>
      ) : null}
    </View>
  );
}
