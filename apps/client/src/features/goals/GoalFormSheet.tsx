import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateGoalRequest, Goal } from "@secondbrain/api-types";
import { FieldRow, Input, Sheet, SplitLayout, Text, useToast } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { DateField } from "@/lib/dates";

import { useSession } from "@/features/auth";
import { attachTags, TagSelect, useAttachWarning } from "@/lib/tags";
import { type Placement, TeamPlacementFields, teamField } from "@/lib/teams";
import {
  firstInvalid,
  useWizard,
  WizardFooter,
  WizardProgress,
  type WizardStep,
} from "@/lib/wizard";

import { GoalPicksField } from "./GoalPicksField";
import {
  dateErrors,
  emptyGoalForm,
  emptyPicks,
  type GoalErrors,
  type GoalField,
  type GoalForm,
  type GoalPicks,
  goalRequest,
  PICK_KINDS,
  pickedIds,
  type PickKind,
  togglePick,
} from "./model";

/**
 * Creates a goal step by step (UX11, T7.7.25): name and description, dates, then optional steps
 * that link tasks, routines and trackers (only those D8 lets a new goal take), and a summary. Both
 * dates are required (PRD D1). What was typed stays if saving fails.
 */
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
  const toast = useToast();
  const [form, setForm] = useState<GoalForm>(emptyGoalForm);
  const [placement, setPlacement] = useState<Placement>(null);
  const [picks, setPicks] = useState<GoalPicks>(emptyPicks);
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const [errors, setErrors] = useState<GoalErrors>({});
  const [tagIds, setTagIds] = useState<string[]>([]);
  const warnUntagged = useAttachWarning();
  const teamId = placement?.team_id ?? null;

  const checkText = () => {
    const missing = form.title.trim() === "";
    setErrors((current) => ({ ...current, title: missing ? "required" : undefined }));
    return !missing;
  };
  const checkDates = () => {
    const found = dateErrors(form.startDate, form.endDate);
    setErrors((current) => ({
      ...current,
      startDate: found.startDate,
      endDate: found.endDate,
    }));
    return Object.keys(found).length === 0;
  };
  const steps: WizardStep[] = [
    { key: "text", title: t("goals.steps.text"), validate: checkText },
    { key: "dates", title: t("goals.steps.dates"), validate: checkDates },
    ...PICK_KINDS.map((kind) => ({ key: kind, title: t(`goals.steps.${kind}`), optional: true })),
    { key: "summary", title: t("goals.steps.summary") },
  ];
  const wizard = useWizard(steps);

  const reset = () => {
    setPlacement(null);
    setForm(emptyGoalForm);
    setPicks(emptyPicks);
    setErrors({});
    setTagIds([]);
    wizard.reset();
  };
  const create = useIdempotentMutation<
    Goal,
    { body: CreateGoalRequest; tagIds: string[]; itemIds: string[] }
  >(
    async ({ body, tagIds: chosen, itemIds }, idempotencyKey) => {
      let goal = await api.goals.create(body, { idempotencyKey });
      warnUntagged(await attachTags(api, goal.item.id, chosen, idempotencyKey));
      // One at a time: each link may share the item with the goal's members (D9).
      let failed = false;
      for (const itemId of itemIds) {
        try {
          goal = await api.goals.link(goal.item.id, itemId, {
            idempotencyKey: `${idempotencyKey}-link-${itemId}`,
          });
        } catch {
          failed = true;
        }
      }
      if (failed) toast.show({ message: t("goals.linksFailed"), tone: "danger" });
      return goal;
    },
    {
      onSuccess: async (goal) => {
        await client.invalidateQueries({ queryKey: ["goals"] });
        reset();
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
    const invalid = firstInvalid(steps);
    const request = goalRequest(form);
    if (invalid !== null || request === null) {
      wizard.goTo(invalid ?? 0);
      return;
    }
    create.mutate({
      body: { ...request, ...teamField(placement) },
      tagIds,
      itemIds: pickedIds(picks),
    });
  };

  const textSection = (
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
  );
  const datesSection = (
    <FieldRow>
      <DateField
        label={t("goals.fields.startDate")}
        value={form.startDate}
        error={errorOf("startDate")}
        onChange={(startDate) => {
          update({ startDate });
        }}
      />
      <DateField
        label={t("goals.fields.endDate")}
        value={form.endDate}
        error={errorOf("endDate")}
        onChange={(endDate) => {
          update({ endDate });
        }}
      />
    </FieldRow>
  );
  const placementSection = (
    <>
      <TeamPlacementFields
        value={placement}
        me={me}
        onChange={(next) => {
          // What a goal may take depends on its team (D8): a new team starts the choice over.
          if ((next?.team_id ?? null) !== teamId) setPicks(emptyPicks);
          setPlacement(next);
        }}
      />
      <TagSelect value={tagIds} onChange={setTagIds} />
    </>
  );
  const picksSection = (kind: PickKind) => (
    <GoalPicksField
      key={kind}
      kind={kind}
      teamId={teamId}
      value={picks[kind]}
      onToggle={(item) => {
        setPicks((current) => togglePick(current, kind, item));
      }}
    />
  );
  const pickedSummary = (
    <View className="gap-2">
      {PICK_KINDS.map((kind, at) => (
        <Pressable
          key={kind}
          accessibilityRole="button"
          accessibilityLabel={t(`goals.steps.${kind}`)}
          onPress={() => {
            wizard.goTo(2 + at);
          }}
          className="gap-0.5 rounded-md border border-border p-3 active:opacity-70"
        >
          <Text variant="label">{t(`goals.steps.${kind}`)}</Text>
          <Text tone="muted">
            {picks[kind].length === 0
              ? t("goals.nothingPicked")
              : picks[kind].map((pick) => pick.title).join(", ")}
          </Text>
        </Pressable>
      ))}
    </View>
  );
  const body = (() => {
    switch (wizard.step?.key) {
      case "text":
        return textSection;
      case "dates":
        return (
          <View className="gap-3">
            {datesSection}
            {placementSection}
          </View>
        );
      case "task":
      case "routine":
      case "tracker":
        return picksSection(wizard.step.key);
      default:
        return (
          <SplitLayout
            main={
              <>
                {textSection}
                {datesSection}
              </>
            }
            aside={
              <>
                {placementSection}
                {pickedSummary}
              </>
            }
          />
        );
    }
  })();

  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("goals.new")}
      closeLabel={t("tags.close")}
      size="wide"
      footer={
        <WizardFooter
          wizard={wizard}
          finishLabel={t("goals.create")}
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
            {t("goals.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
