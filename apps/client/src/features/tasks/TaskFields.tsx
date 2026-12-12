import { FieldRow, FilterPill, HeadlineInput, Input, Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { DateField, deviceTimeZone, todayIn } from "@/lib/dates";

import { type DraftErrors, type DraftField, quickDueDays, type TaskDraft } from "./model";

/**
 * Title, description and dates (PRD G1), shared by the create form and the detail screen. The
 * step-by-step creation shows the text and the dates on different steps (UX11).
 */
export function TaskFields({
  draft,
  errors,
  onChange,
  parts = "all",
  creating = false,
  autoFocus = false,
}: {
  draft: TaskDraft;
  errors: DraftErrors;
  onChange: (changes: Partial<TaskDraft>) => void;
  parts?: "all" | "text" | "dates";
  /** The creation window: the title typed large, and due days offered with one press. */
  creating?: boolean;
  /** Puts the cursor in the large title as the window opens. */
  autoFocus?: boolean;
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
          {creating ? (
            <HeadlineInput
              label={t("tasks.fields.title")}
              placeholder={t("tasks.titlePlaceholder")}
              autoFocus={autoFocus}
              value={draft.title}
              maxLength={500}
              error={errorOf("title")}
              onChangeText={(title) => {
                onChange({ title });
              }}
            />
          ) : (
            <Input
              label={t("tasks.fields.title")}
              value={draft.title}
              maxLength={500}
              error={errorOf("title")}
              onChangeText={(title) => {
                onChange({ title });
              }}
            />
          )}
          <Input
            label={t("tasks.fields.description")}
            {...(creating
              ? { hideLabel: true, placeholder: t("tasks.descriptionPlaceholder") }
              : {})}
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
      {creating && parts !== "text" ? (
        <View className="flex-row flex-wrap items-center gap-2">
          <Text variant="meta" weight={400} tone="muted">
            {t("tasks.quickDue.label")}
          </Text>
          {quickDueDays(todayIn(deviceTimeZone())).map(({ key, day }) => (
            <FilterPill
              key={key}
              label={t(`tasks.quickDue.${key}`)}
              accessibilityLabel={t("tasks.quickDue.for", { day: t(`tasks.quickDue.${key}`) })}
              selected={draft.dueDate === day}
              onPress={() => {
                onChange({ dueDate: draft.dueDate === day ? "" : day });
              }}
            />
          ))}
        </View>
      ) : null}
    </View>
  );
}
