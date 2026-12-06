import { useIdempotentMutation, useApi } from "@secondbrain/api-client/react";
import type { Goal, UpdateGoalRequest } from "@secondbrain/api-types";
import { Button, FieldRow, Sheet, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { DateField } from "@/lib/dates";

import { dateErrors, datesRequest, type GoalErrors } from "./model";

/**
 * Moves a goal's start and end dates after creation (PRD D1, D7). The server recomputes the
 * overlap with each routine (D5), so the progress and pace are loaded again.
 */
export function GoalDatesSheet({
  goal,
  visible,
  onClose,
}: {
  goal: Goal;
  visible: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const id = goal.item.id;
  const [startDate, setStartDate] = useState(goal.start_date);
  const [endDate, setEndDate] = useState(goal.end_date);
  const [errors, setErrors] = useState<GoalErrors>({});

  // Each opening starts from the goal's current dates.
  useEffect(() => {
    if (visible) {
      setStartDate(goal.start_date);
      setEndDate(goal.end_date);
      setErrors({});
    }
  }, [visible, goal.start_date, goal.end_date]);

  const save = useIdempotentMutation<Goal, UpdateGoalRequest>(
    (body, idempotencyKey) => api.goals.update(id, body, { idempotencyKey }),
    {
      onSuccess: async (next) => {
        client.setQueryData(["goal", id], next);
        onClose();
        await Promise.all([
          client.invalidateQueries({ queryKey: ["goal", id, "progress"] }),
          client.invalidateQueries({ queryKey: ["goals"] }),
          client.invalidateQueries({ queryKey: ["today"] }),
          client.invalidateQueries({ queryKey: ["calendar"] }),
        ]);
      },
    },
  );

  const errorOf = (field: "startDate" | "endDate") => {
    const error = errors[field];
    return error === undefined ? undefined : t(`goals.errors.${error}`);
  };
  const submit = () => {
    const found = dateErrors(startDate, endDate);
    setErrors(found);
    if (Object.keys(found).length > 0) {
      return;
    }
    const request = datesRequest(goal, startDate, endDate);
    if (request === null) {
      onClose();
      return;
    }
    save.mutate(request);
  };

  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("goals.editDatesTitle")}
      closeLabel={t("tags.close")}
      footer={
        <Button
          title={t("goals.saveDates")}
          loading={save.isPending}
          disabled={save.isPending}
          onPress={submit}
        />
      }
    >
      <View className="gap-3">
        <FieldRow>
          <DateField
            label={t("goals.fields.startDate")}
            value={startDate}
            error={errorOf("startDate")}
            onChange={setStartDate}
          />
          <DateField
            label={t("goals.fields.endDate")}
            value={endDate}
            error={errorOf("endDate")}
            onChange={setEndDate}
          />
        </FieldRow>
        <Text variant="caption" tone="muted">
          {t("goals.editDatesHint")}
        </Text>
        {save.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("goals.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
