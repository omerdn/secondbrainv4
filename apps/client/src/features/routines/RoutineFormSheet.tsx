import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateRoutineRequest, Routine } from "@secondbrain/api-types";
import {
  FieldRow,
  Icon,
  IconButton,
  Input,
  NumberStepper,
  SegmentedControl,
  SplitLayout,
  StatePressable,
  TagChip,
  Text,
  themes,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import {
  type CreationExtras,
  emptyExtras,
  GoalField,
  MembersField,
  PagesField,
  useShareAfterCreate,
} from "@/lib/creation";
import { firstInvalid, useWizard, type WizardStep, WizardWindow } from "@/lib/wizard";
import { attachTags, TagSelect, useAttachWarning } from "@/lib/tags";
import { type Placement, TeamPlacementFields, teamField } from "@/lib/teams";

import { deviceTimeZone, todayIn, DateField, useDateFormat } from "@/lib/dates";

import { describePlan, formatDay, formatMonthDay, monthName, planLine } from "./describe";
import {
  addReminder,
  DAILY_TARGET_MAX,
  buildRrule,
  emptyForm,
  FREQUENCIES,
  type FormErrors,
  type FormField,
  isYearlyDate,
  LAST_DAY,
  nextOccurrences,
  timeOf,
  PREVIEW_COUNT,
  type RoutineForm,
  toggle,
  validateForm,
  WEEKDAYS,
} from "./recurrence";
import { LinkedTrackersField } from "./LinkedTrackers";
import { TimeField } from "./TimeField";

const MONTH_DAYS = Array.from({ length: 31 }, (_, i) => i + 1);
const MONTHS = Array.from({ length: 12 }, (_, i) => i + 1);

function Label({ children }: { children: string }) {
  return (
    <Text variant="small" weight={600}>
      {children}
    </Text>
  );
}

function FieldError({ message }: { message: string | undefined }) {
  return message === undefined ? null : (
    <Text tone="danger" variant="meta">
      {message}
    </Text>
  );
}

/** The next occurrences of the plan as typed so far (T2.2.5 "önizleme"). */
function PlanPreview({ form }: { form: RoutineForm }) {
  const { t, i18n } = useTranslation();
  const dateFormat = useDateFormat();
  const interval = Number(form.interval.trim());
  const valid = Number.isInteger(interval) && interval >= 1;
  const rrule = valid ? buildRrule(form, interval) : "";
  const from = todayIn(form.timezone);
  const end = form.endDate.trim() === "" ? undefined : form.endDate.trim();
  const days = useMemo(
    () =>
      rrule === "" ? [] : nextOccurrences(rrule, form.startDate.trim(), from, PREVIEW_COUNT, end),
    [rrule, form.startDate, from, end],
  );
  return (
    <View
      className="gap-1.5 rounded-md border border-border p-3"
      accessibilityLabel={t("routines.preview")}
    >
      <Label>{t("routines.preview")}</Label>
      {rrule === "" ? (
        <Text tone="muted">{t("routines.incomplete")}</Text>
      ) : (
        <View className="gap-1">
          <Text>{describePlan(rrule, t, i18n.language)}</Text>
          {days.length === 0 ? (
            <Text tone="muted">{t("routines.noPreview")}</Text>
          ) : (
            days.map((day) => (
              <Text key={day} tone="muted">
                {formatDay(day, i18n.language, dateFormat)}
              </Text>
            ))
          )}
        </View>
      )}
    </View>
  );
}

/** One weekday of the plan: filled when chosen (design "Belirli günler"). */
function DayToggle({
  label,
  selected,
  onPress,
}: {
  label: string;
  selected: boolean;
  onPress: () => void;
}) {
  const c = themes[useScheme()];
  return (
    <StatePressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ selected }}
      aria-pressed={selected}
      onPress={onPress}
      className="flex-1 items-center justify-center"
      style={({ hovered }) => ({
        height: 44,
        borderRadius: 12,
        borderWidth: 1,
        borderColor: selected ? c.primary : hovered ? c["border-hover"] : c.border,
        backgroundColor: selected ? c.primary : c.surface,
        ...webTransition(),
      })}
    >
      <Text
        variant="small"
        weight={selected ? 700 : 600}
        tone="inherit"
        numberOfLines={1}
        style={{ color: selected ? c["on-primary"] : c["ink-2"] }}
      >
        {label}
      </Text>
    </StatePressable>
  );
}

/**
 * Creates a routine step by step (PRD UX11): title, plan, daily target and reminders, pages to
 * link (optional), then goal, tags, team and members, and a summary where everything stays editable
 * (R1-R3, R13).
 */
export function RoutineFormSheet({
  visible,
  onClose,
  onCreated,
}: {
  visible: boolean;
  onClose: () => void;
  onCreated: (routine: Routine) => void;
}) {
  const { t, i18n } = useTranslation();
  const c = themes[useScheme()];
  const api = useApi();
  const client = useQueryClient();
  const initial = () => {
    const zone = deviceTimeZone();
    return emptyForm(todayIn(zone), zone);
  };
  const [form, setForm] = useState<RoutineForm>(initial);
  const [placement, setPlacement] = useState<Placement>(null);
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const [errors, setErrors] = useState<FormErrors>({});
  const [hour, setHour] = useState("");
  const [minute, setMinute] = useState("");
  const [timeError, setTimeError] = useState(false);
  const [month, setMonth] = useState(1);
  const [day, setDay] = useState("");
  const [dateError, setDateError] = useState(false);
  const [tagIds, setTagIds] = useState<string[]>([]);
  const [linkedTrackers, setLinkedTrackers] = useState<string[] | null>(null);
  const [extras, setExtras] = useState<CreationExtras>(() => emptyExtras("assignee"));
  const warnUntagged = useAttachWarning();
  const { share, dialog } = useShareAfterCreate();
  // The wizard is made below, after the steps that read this form's state.
  const resetWizard = useRef<() => void>(() => undefined);
  const create = useIdempotentMutation<
    { routine: Routine; key: string },
    { body: CreateRoutineRequest; tagIds: string[]; trackerIds: string[] }
  >(
    async ({ body, tagIds: chosen, trackerIds }, idempotencyKey) => {
      const created = await api.routines.create(body, { idempotencyKey });
      warnUntagged(await attachTags(api, created.item.id, chosen, idempotencyKey));
      if (trackerIds.length > 0) {
        // R14: "Takibe işle"; a retry links the same trackers again, which changes nothing.
        await api.routines.setTrackers(
          created.item.id,
          { tracker_ids: trackerIds },
          { idempotencyKey: `${idempotencyKey}:trackers` },
        );
      }
      return { routine: created, key: idempotencyKey };
    },
    {
      onSuccess: async ({ routine, key }) => {
        await client.invalidateQueries({ queryKey: ["routines"] });
        share(routine.item.id, extras, key, () => {
          setPlacement(null);
          setForm(initial());
          setErrors({});
          setTagIds([]);
          setLinkedTrackers(null);
          setExtras(emptyExtras("assignee"));
          resetWizard.current();
          onCreated(routine);
        });
      },
    },
  );
  const update = (changes: Partial<RoutineForm>) => {
    setForm((current) => ({ ...current, ...changes }));
  };
  const errorOf = (field: FormField) => {
    const error = errors[field];
    return error === undefined ? undefined : t(`routines.errors.${error}`);
  };
  const addTime = () => {
    const normalized = timeOf(hour, minute);
    if (normalized === null) {
      setTimeError(true);
      return;
    }
    setTimeError(false);
    setHour("");
    setMinute("");
    update({ reminders: addReminder(form.reminders, normalized) });
  };
  const addDate = () => {
    const date = { month, day: Number(day.trim()) };
    if (!/^\d{1,2}$/.test(day.trim()) || !isYearlyDate(date)) {
      setDateError(true);
      return;
    }
    setDateError(false);
    setDay("");
    if (!form.yearlyDates.some((d) => d.month === date.month && d.day === date.day)) {
      update({ yearlyDates: [...form.yearlyDates, date] });
    }
  };
  const fieldsValid = (fields: readonly FormField[]) => {
    const found = validateForm(form).errors ?? {};
    setErrors(found);
    return fields.every((field) => found[field] === undefined);
  };
  const steps: WizardStep[] = [
    {
      key: "title",
      title: t("routines.steps.title"),
      validate: () => fieldsValid(["title"]),
    },
    {
      key: "plan",
      title: t("routines.steps.plan"),
      validate: () =>
        fieldsValid(["interval", "weekdays", "monthDays", "yearlyDates", "startDate", "endDate"]),
    },
    {
      key: "target",
      title: t("routines.steps.target"),
      validate: () => fieldsValid(["dailyTarget", "reminders"]),
    },
    { key: "pages", title: t("routines.steps.pages"), optional: true },
    { key: "details", title: t("routines.steps.details") },
    { key: "summary", title: t("routines.steps.summary") },
  ];
  const wizard = useWizard(steps);
  resetWizard.current = wizard.reset;
  const submit = () => {
    const invalid = firstInvalid(steps);
    if (invalid !== null) {
      wizard.goTo(invalid);
      return;
    }
    const result = validateForm(form);
    if (result.errors !== undefined) {
      setErrors(result.errors);
      return;
    }
    setErrors({});
    create.mutate({
      body: { ...result.request, ...teamField(placement) },
      tagIds,
      // A team routine has no personal owner, so R14 cannot hold.
      trackerIds: placement === null ? (linkedTrackers ?? []) : [],
    });
  };

  const titleSection = (
    <View className="gap-3">
      <Input
        label={t("routines.fields.title")}
        autoFocus={wizard.index === 0}
        placeholder={t("routines.titleExample")}
        value={form.title}
        error={errorOf("title")}
        onChangeText={(title) => {
          update({ title });
        }}
      />
    </View>
  );
  const planSection = (
    <View className="gap-3">
      <View className="gap-1.5">
        <Label>{t("routines.fields.frequency")}</Label>
        <SegmentedControl
          fill
          label={t("routines.fields.frequency")}
          segments={FREQUENCIES.map((value) => ({
            value,
            label: t(`routines.frequency.${value}`),
          }))}
          value={form.frequency}
          onChange={(frequency) => {
            update({ frequency });
          }}
        />
      </View>
      <Input
        label={t("routines.fields.interval", {
          unit: t(`routines.intervalUnit.${form.frequency}`),
        })}
        value={form.interval}
        keyboardType="number-pad"
        maxLength={2}
        error={errorOf("interval")}
        onChangeText={(interval) => {
          update({ interval });
        }}
      />
      {form.frequency === "weekly" ? (
        <View className="gap-1.5">
          <Label>{t("routines.fields.weekdays")}</Label>
          <View className="flex-row" style={{ gap: 6 }}>
            {WEEKDAYS.map((code) => (
              <DayToggle
                key={code}
                label={t(`routines.weekday.${code}`)}
                selected={form.weekdays.includes(code)}
                onPress={() => {
                  update({ weekdays: toggle(form.weekdays, code) });
                }}
              />
            ))}
          </View>
          <FieldError message={errorOf("weekdays")} />
        </View>
      ) : null}
      {form.frequency === "monthly" ? (
        <View className="gap-1.5">
          <Label>{t("routines.fields.monthDays")}</Label>
          <View className="flex-row flex-wrap gap-2">
            {[...MONTH_DAYS, LAST_DAY].map((value) => (
              <TagChip
                key={value}
                label={value === LAST_DAY ? t("routines.lastDay") : String(value)}
                selected={form.monthDays.includes(value)}
                onPress={() => {
                  update({ monthDays: toggle(form.monthDays, value) });
                }}
              />
            ))}
          </View>
          <FieldError message={errorOf("monthDays")} />
        </View>
      ) : null}
      {form.frequency === "yearly" ? (
        <View className="gap-1.5">
          <Label>{t("routines.fields.month")}</Label>
          <View className="flex-row flex-wrap gap-2">
            {MONTHS.map((value) => (
              <TagChip
                key={value}
                label={monthName(value, i18n.language)}
                selected={month === value}
                onPress={() => {
                  setMonth(value);
                }}
              />
            ))}
          </View>
          <View className="flex-row items-end gap-2">
            <View className="flex-1">
              <Input
                label={t("routines.fields.day")}
                value={day}
                keyboardType="number-pad"
                maxLength={2}
                error={dateError ? t("routines.errors.invalidDate") : undefined}
                onChangeText={setDay}
              />
            </View>
            <IconButton icon="add" tone="primary" label={t("routines.addDate")} onPress={addDate} />
          </View>
          <View className="flex-row flex-wrap gap-2">
            {form.yearlyDates.map((date) => {
              const label = formatMonthDay(date.month, date.day, i18n.language);
              return (
                <TagChip
                  key={`${String(date.month)}-${String(date.day)}`}
                  label={label}
                  removeLabel={t("routines.removeDate", { date: label })}
                  onRemove={() => {
                    update({ yearlyDates: form.yearlyDates.filter((d) => d !== date) });
                  }}
                />
              );
            })}
          </View>
          <FieldError message={errorOf("yearlyDates")} />
        </View>
      ) : null}
      <FieldRow>
        <DateField
          label={t("routines.fields.startDate")}
          value={form.startDate}
          error={errorOf("startDate")}
          onChange={(startDate) => {
            update({ startDate });
          }}
        />
        <DateField
          label={t("routines.fields.endDate")}
          value={form.endDate}
          error={errorOf("endDate")}
          onChange={(endDate) => {
            update({ endDate });
          }}
        />
      </FieldRow>
      <PlanPreview form={form} />
    </View>
  );
  const targetSection = (
    <View className="gap-3">
      <NumberStepper
        label={t("routines.fields.dailyTarget")}
        hint={t("routines.targetHint")}
        value={form.dailyTarget}
        max={DAILY_TARGET_MAX}
        decreaseLabel={t("routines.targetLess")}
        increaseLabel={t("routines.targetMore")}
        error={errorOf("dailyTarget")}
        onChangeText={(dailyTarget) => {
          update({ dailyTarget });
        }}
      />
      <View
        style={{
          gap: 8,
          paddingHorizontal: 16,
          paddingVertical: 14,
          borderRadius: 14,
          backgroundColor: c.bg,
        }}
      >
        <TimeField
          label={t("routines.fields.reminder")}
          hour={hour}
          minute={minute}
          error={timeError ? t("routines.errors.invalidTime") : undefined}
          onChange={(h, m) => {
            setHour(h);
            setMinute(m);
          }}
          onSubmit={addTime}
          action={
            <IconButton icon="add" tone="primary" label={t("routines.addTime")} onPress={addTime} />
          }
        />
        <View className="flex-row flex-wrap gap-2">
          {form.reminders.map((reminder) => (
            <TagChip
              key={reminder}
              label={reminder}
              removeLabel={t("routines.removeTime", { time: reminder })}
              onRemove={() => {
                update({ reminders: form.reminders.filter((r) => r !== reminder) });
              }}
            />
          ))}
        </View>
        <FieldError message={errorOf("reminders")} />
      </View>
      <Input
        label={t("routines.fields.timezone")}
        value={form.timezone}
        autoCapitalize="none"
        onChangeText={(timezone) => {
          update({ timezone });
        }}
      />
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
  const detailsSection = (
    <View className="gap-3">
      <TeamPlacementFields
        value={placement}
        me={me}
        onChange={(next) => {
          // A goal of another team does not fit the item any more (D12).
          if ((next?.team_id ?? null) !== (placement?.team_id ?? null)) {
            setExtras((current) => ({ ...current, goal: null }));
          }
          setPlacement(next);
        }}
      />
      <GoalField
        me={me}
        teamId={placement?.team_id ?? null}
        value={extras.goal}
        onChange={(goal) => {
          setExtras((current) => ({ ...current, goal }));
        }}
      />
      <TagSelect value={tagIds} onChange={setTagIds} />
      {placement === null ? (
        <LinkedTrackersField me={me} value={linkedTrackers} onChange={setLinkedTrackers} />
      ) : null}
      <MembersField
        kind="routine"
        value={extras}
        onChange={(changes) => {
          setExtras((current) => ({ ...current, ...changes }));
        }}
      />
    </View>
  );
  const body = (() => {
    switch (wizard.step?.key) {
      case "title":
        return titleSection;
      case "plan":
        return planSection;
      case "target":
        return targetSection;
      case "pages":
        return pagesSection;
      case "details":
        return detailsSection;
      default:
        return (
          <SplitLayout
            main={
              <>
                {titleSection}
                {planSection}
                {targetSection}
              </>
            }
            aside={
              <>
                {detailsSection}
                <Text variant="small" weight={600}>
                  {t("routines.steps.pages")}
                </Text>
                {pagesSection}
              </>
            }
          />
        );
    }
  })();

  return (
    <>
      <WizardWindow
        visible={visible}
        onClose={onClose}
        title={t("routines.new")}
        icon={
          <View
            className="items-center justify-center"
            style={{
              width: 36,
              height: 36,
              borderRadius: 10,
              backgroundColor: c["type-rutin-soft"],
            }}
          >
            <Icon icon="routine" size={18} strokeWidth={2} color={c["amber-icon"]} />
          </View>
        }
        steps={steps}
        wizard={wizard}
        finishLabel={t("routines.create")}
        busy={create.isPending}
        onFinish={submit}
        error={create.isError ? t("routines.saveFailed") : undefined}
        note={
          wizard.index === 0 ? null : (
            <Text variant="meta" weight={400} tone="muted" numberOfLines={2}>
              {planLine(form, t, i18n.language)}
            </Text>
          )
        }
      >
        {body}
      </WizardWindow>
      {dialog}
    </>
  );
}
