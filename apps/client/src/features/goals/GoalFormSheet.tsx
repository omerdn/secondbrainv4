import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateGoalRequest, Goal } from "@secondbrain/api-types";
import { Button, FieldRow, Input, Sheet, SplitLayout, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import { attachTags, TagSelect, useAttachWarning } from "@/lib/tags";
import { type Placement, TeamPlacementFields, teamField } from "@/lib/teams";

import {
  emptyGoalForm,
  type GoalErrors,
  type GoalField,
  type GoalForm,
  goalErrors,
  goalRequest,
} from "./model";

/** Creates a goal; both dates are required (PRD D1). What was typed stays if saving fails. */
export function GoalFormSheet({
  visible,
  onClose,
  onCreated,
}: {
  visible: boolean;
  onClose: () => void;
  onCreated: (goal: Goal) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [form, setForm] = useState<GoalForm>(emptyGoalForm);
  const [placement, setPlacement] = useState<Placement>(null);
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const [errors, setErrors] = useState<GoalErrors>({});
  const [tagIds, setTagIds] = useState<string[]>([]);
  const warnUntagged = useAttachWarning();
  const create = useIdempotentMutation<Goal, { body: CreateGoalRequest; tagIds: string[] }>(
    async ({ body, tagIds: chosen }, idempotencyKey) => {
      const created = await api.goals.create(body, { idempotencyKey });
      warnUntagged(await attachTags(api, created.item.id, chosen, idempotencyKey));
      return created;
    },
    {
      onSuccess: async (goal) => {
        setPlacement(null);
        await client.invalidateQueries({ queryKey: ["goals"] });
        setForm(emptyGoalForm);
        setErrors({});
        setTagIds([]);
        onCreated(goal);
      },
    },
  );
  const update = (changes: Partial<GoalForm>) => {
    setForm((current) => ({ ...current, ...changes }));
  };
  const errorOf = (field: GoalField) => {
    const error = errors[field];
    return error === undefined ? undefined : t(`goals.errors.${error}`);
  };
  const submit = () => {
    const request = goalRequest(form);
    if (request === null) {
      setErrors(goalErrors(form));
      return;
    }
    setErrors({});
    create.mutate({ body: { ...request, ...teamField(placement) }, tagIds });
  };

  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("goals.new")}
      closeLabel={t("tags.close")}
      size="wide"
      footer={
        <Button
          title={t("goals.create")}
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
              <Input
                label={t("goals.fields.title")}
                value={form.title}
                error={errorOf("title")}
                onChangeText={(title) => {
                  update({ title });
                }}
              />
              <Input
                label={t("goals.fields.description")}
                value={form.description}
                multiline
                onChangeText={(description) => {
                  update({ description });
                }}
              />
            </>
          }
          aside={
            <>
              <TeamPlacementFields value={placement} me={me} onChange={setPlacement} />
              <FieldRow>
                <Input
                  label={t("goals.fields.startDate")}
                  placeholder="2026-12-01"
                  value={form.startDate}
                  error={errorOf("startDate")}
                  onChangeText={(startDate) => {
                    update({ startDate });
                  }}
                />
                <Input
                  label={t("goals.fields.endDate")}
                  placeholder="2026-12-31"
                  value={form.endDate}
                  error={errorOf("endDate")}
                  onChangeText={(endDate) => {
                    update({ endDate });
                  }}
                />
              </FieldRow>
              <TagSelect value={tagIds} onChange={setTagIds} />
            </>
          }
        />
        {create.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("goals.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
