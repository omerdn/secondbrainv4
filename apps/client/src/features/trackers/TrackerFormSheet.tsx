import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateTrackerRequest, Tracker } from "@secondbrain/api-types";
import { Button, Input, FieldRow, Sheet, SplitLayout, TagChip, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { DateField, formatDay, isDay } from "@/lib/dates";

import { useSession } from "@/features/auth";
import { attachTags, TagSelect, useAttachWarning } from "@/lib/tags";
import { type Placement, TeamPlacementFields, teamField } from "@/lib/teams";

import {
  AGGREGATIONS,
  DIRECTIONS,
  emptyForm,
  type FormErrors,
  type FormField,
  PERIODS,
  type Preset,
  PRESETS,
  presetOf,
  presetSettings,
  type TrackerForm,
  validateForm,
} from "./model";

function Choice<T extends string>({
  label,
  options,
  value,
  optionLabel,
  onChange,
}: {
  label: string;
  options: readonly T[];
  value: T | null;
  optionLabel: (option: T) => string;
  onChange: (option: T) => void;
}) {
  return (
    <View className="gap-1.5">
      <Text variant="small" weight={600}>
        {label}
      </Text>
      <View className="flex-row flex-wrap gap-2">
        {options.map((option) => (
          <TagChip
            key={option}
            label={optionLabel(option)}
            selected={option === value}
            onPress={() => {
              onChange(option);
            }}
          />
        ))}
      </View>
    </View>
  );
}

/**
 * Creates a tracker on one screen (PRD K1, K5, T1): a preset first, then a sentence such as
 * "Every week at least 3 times"; direction and aggregation sit under "Advanced". What was typed
 * stays in the form if saving fails.
 */
export function TrackerFormSheet({
  visible,
  initialPreset,
  onClose,
  onCreated,
}: {
  visible: boolean;
  /** The preset chosen before the window opened, such as from the Trackers page's tiles. */
  initialPreset?: Preset;
  onClose: () => void;
  onCreated: (tracker: Tracker) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [form, setForm] = useState<TrackerForm>(emptyForm);
  const [placement, setPlacement] = useState<Placement>(null);
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const [errors, setErrors] = useState<FormErrors>({});
  const [tagIds, setTagIds] = useState<string[]>([]);
  const warnUntagged = useAttachWarning();
  const create = useIdempotentMutation<Tracker, { body: CreateTrackerRequest; tagIds: string[] }>(
    async ({ body, tagIds: chosen }, idempotencyKey) => {
      const created = await api.trackers.create(body, { idempotencyKey });
      warnUntagged(await attachTags(api, created.item.id, chosen, idempotencyKey));
      return created;
    },
    {
      onSuccess: async (tracker) => {
        setPlacement(null);
        await client.invalidateQueries({ queryKey: ["trackers"] });
        setForm(emptyForm);
        setErrors({});
        setTagIds([]);
        setAdvanced(false);
        onCreated(tracker);
      },
    },
  );
  const [advanced, setAdvanced] = useState(false);
  const countUnit = t("trackers.countUnit");
  useEffect(() => {
    if (!visible || initialPreset === undefined) return;
    setForm((current) => ({
      ...current,
      ...presetSettings(initialPreset),
      unit: initialPreset === "count" && current.unit.trim() === "" ? countUnit : current.unit,
    }));
  }, [visible, initialPreset, countUnit]);
  const update = (changes: Partial<TrackerForm>) => {
    setForm((current) => ({ ...current, ...changes }));
  };
  const preset = presetOf(form);
  const choosePreset = (next: Preset) => {
    // A count is "times" unless the person already named the unit.
    const unit = next === "count" && form.unit.trim() === "" ? t("trackers.countUnit") : form.unit;
    update({ ...presetSettings(next), unit });
  };
  const period =
    form.period === "range" && isDay(form.rangeStart) && isDay(form.rangeEnd)
      ? t("trackers.rangePhrase", {
          start: formatDay(form.rangeStart),
          end: formatDay(form.rangeEnd),
        })
      : t(`trackers.periodPhrase.${form.period}`);
  const sentence = t(`trackers.sentence.${form.aggregation}`, {
    period,
    compare: form.direction === "limit" ? t("trackers.atMost") : t("trackers.atLeast"),
    target: form.target.trim() === "" ? "…" : form.target.trim(),
    unit: form.unit.trim(),
  }).trim();
  const errorOf = (field: FormField) => {
    const error = errors[field];
    return error === undefined ? undefined : t(`trackers.errors.${error}`);
  };
  const submit = () => {
    const result = validateForm(form);
    if (result.errors !== undefined) {
      setErrors(result.errors);
      return;
    }
    setErrors({});
    create.mutate({ body: { ...result.request, ...teamField(placement) }, tagIds });
  };

  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("trackers.new")}
      closeLabel={t("tags.close")}
      size="wide"
      footer={
        <Button
          title={t("trackers.create")}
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
                label={t("trackers.fields.title")}
                value={form.title}
                error={errorOf("title")}
                onChangeText={(title) => {
                  update({ title });
                }}
              />
              <Input
                label={t("trackers.fields.description")}
                value={form.description}
                multiline
                maxLength={2000}
                onChangeText={(description) => {
                  update({ description });
                }}
              />
              <View className="gap-1.5">
                <Choice
                  label={t("trackers.presetQuestion")}
                  options={PRESETS}
                  value={preset}
                  optionLabel={(option) => t(`trackers.preset.${option}`)}
                  onChange={choosePreset}
                />
                {preset === null ? null : (
                  <Text tone="muted">{t(`trackers.presetHint.${preset}`)}</Text>
                )}
              </View>
              <Choice
                label={t("trackers.when")}
                options={PERIODS}
                value={form.period}
                optionLabel={(option) => t(`trackers.periodPhrase.${option}`)}
                onChange={(period) => {
                  update({ period });
                }}
              />
              {form.period === "range" ? (
                <FieldRow>
                  <DateField
                    label={t("trackers.fields.rangeStart")}
                    value={form.rangeStart}
                    error={errorOf("rangeStart")}
                    onChange={(rangeStart) => {
                      update({ rangeStart });
                    }}
                  />
                  <DateField
                    label={t("trackers.fields.rangeEnd")}
                    value={form.rangeEnd}
                    error={errorOf("rangeEnd")}
                    onChange={(rangeEnd) => {
                      update({ rangeEnd });
                    }}
                  />
                </FieldRow>
              ) : null}
              <View className="flex-row flex-wrap items-start gap-2">
                <Text className="pt-8">
                  {form.direction === "limit" ? t("trackers.atMost") : t("trackers.atLeast")}
                </Text>
                <View className="min-w-24 flex-1">
                  <Input
                    label={t("trackers.fields.target")}
                    value={form.target}
                    keyboardType="decimal-pad"
                    error={errorOf("target")}
                    onChangeText={(target) => {
                      update({ target });
                    }}
                  />
                </View>
                <View className="min-w-32 flex-1">
                  <Input
                    label={t("trackers.fields.unit")}
                    hint={t("trackers.fields.unitHint")}
                    value={form.unit}
                    maxLength={30}
                    error={errorOf("unit")}
                    onChangeText={(unit) => {
                      update({ unit });
                    }}
                  />
                </View>
              </View>
              <View className="gap-1 rounded-md bg-surface-2 p-3">
                <Text variant="small" weight={600}>
                  {t("trackers.summary")}
                </Text>
                <Text accessibilityLiveRegion="polite">{sentence}</Text>
              </View>
              <Button
                title={t("trackers.advanced")}
                variant="ghost"
                size="sm"
                className="self-start"
                accessibilityState={{ expanded: advanced }}
                onPress={() => {
                  setAdvanced((open) => !open);
                }}
              />
              {advanced ? (
                <View className="gap-3">
                  <Choice
                    label={t("trackers.fields.direction")}
                    options={DIRECTIONS}
                    value={form.direction}
                    optionLabel={(option) => t(`trackers.direction.${option}`)}
                    onChange={(direction) => {
                      update({ direction });
                    }}
                  />
                  <Choice
                    label={t("trackers.fields.aggregation")}
                    options={AGGREGATIONS}
                    value={form.aggregation}
                    optionLabel={(option) => t(`trackers.aggregation.${option}`)}
                    onChange={(aggregation) => {
                      update({ aggregation });
                    }}
                  />
                </View>
              ) : null}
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
            {t("trackers.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
