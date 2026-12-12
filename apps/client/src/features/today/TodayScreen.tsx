import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type {
  HomePreferences,
  Item,
  RoutineDay,
  RoutineToday,
  Task,
  Today,
  TrackerAmount,
} from "@secondbrain/api-types";
import {
  Button,
  EmptyState,
  Icon,
  IconButton,
  Input,
  Sheet,
  Text,
  themes,
  useEffects,
  useScheme,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useFocusEffect, useRouter } from "expo-router";
import { type ComponentRef, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Platform, TextInput, useWindowDimensions, View } from "react-native";

import { useSession } from "@/features/auth";
import { useCreate } from "@/features/create";
import { refreshWidgets } from "@/features/glance";
import { useTrackerAmounts } from "@/features/routines";
import { SessionGlanceCard } from "@/features/sessions";
import { Screen } from "@/features/shell";
import { WrappedCards } from "@/features/wrapped";
import { useDoneToast } from "@/lib/complete-task";
import { addDays, deviceTimeZone, todayIn } from "@/lib/dates";
import { useOpenItem } from "@/lib/detail";
import { ModuleWidgets } from "@/lib/modules";
import { useTagFilter } from "@/lib/tag-filter";

import {
  daysFrom,
  dayProgress,
  filterToday,
  firstName,
  greetingOf,
  longDay,
  parseThreshold,
  summaryOf,
} from "./model";
import { EmptyNext, GoalRow, ItemRow, ProgressRing, SectionCard, TaskRow } from "./parts";

/** Below this width Today is one column with a smaller greeting (design: Bugün mobil). */
const WIDE = 768;
/** Routines with more repeats than this show the count alone, without dots. */
const MAX_DOTS = 10;

/** The Today screen (PRD H1-H7, design: Bugün): everything for the day in one place. */
export function TodayScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const openAny = useOpenItem();
  const create = useCreate();
  const today = todayIn(deviceTimeZone());
  const key = ["today", today] as const;
  const { ids } = useTagFilter();
  // Narrowed on the way out; the cache keeps the whole day for in-place updates (E6).
  const narrow = useCallback((day: Today) => filterToday(day, ids), [ids]);
  const screen = useQuery({ queryKey: key, queryFn: () => api.today.get(today), select: narrow });
  const [settings, setSettings] = useState(false);
  // The Android widget shows the same day (T7.3.2): redraw it whenever Today changes.
  useEffect(() => {
    if (screen.data !== undefined) refreshWidgets();
  }, [screen.data]);

  const open = (path: string) => {
    const href = path as Href;
    router.push(href);
  };
  const openItem = (item: Item) => {
    openAny(item.kind, item.id);
  };
  // A marked routine: its day changes in place; the rest (resume, forgotten) refetches.
  const markedDay = (routineId: string, day: RoutineDay) => {
    client.setQueryData<Today>(key, (current) =>
      current === undefined
        ? current
        : {
            ...current,
            routines: current.routines.map((r) => (r.item.id === routineId ? { ...r, day } : r)),
          },
    );
    void client.invalidateQueries({ queryKey: ["routine", routineId] });
  };
  const moved = () => {
    void client.invalidateQueries({ queryKey: ["today"] });
    void client.invalidateQueries({ queryKey: ["tasks"] });
    void client.invalidateQueries({ queryKey: ["board"] });
  };

  const header = <TodayHeader day={today} data={screen.data} />;
  if (screen.isPending || screen.isError) {
    return (
      <Screen title={t("nav.today")} width="today" header={header}>
        {screen.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : (
          <EmptyState
            title={t("today.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void screen.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }
  const data = screen.data;
  const routinesDone = data.routines.filter((r) => r.day.complete).length;
  const allYesterday =
    data.overdue.length > 0 && data.overdue.every((d) => daysFrom(data.today, d.due_date) === -1);

  return (
    <Screen title={t("nav.today")} width="today" header={header}>
      <QuickAdd
        onSubmit={(title) => {
          create.open("task", { title });
        }}
      />
      <View
        className="flex-row flex-wrap items-start"
        style={{ gap: 24, marginTop: 12 }}
        testID="today-columns"
      >
        <View style={{ flexGrow: 2, flexShrink: 1, flexBasis: 520, minWidth: 0, gap: 24 }}>
          {data.overdue.length === 0 ? null : (
            <SectionCard
              title={t("today.overdue")}
              aside={
                <Pill>
                  {allYesterday
                    ? t("today.overdueYesterday")
                    : t("today.overdueCount", { count: data.overdue.length })}
                </Pill>
              }
            >
              {data.overdue.map((task, i) => (
                <TaskRow
                  key={task.item.id}
                  task={task}
                  today={data.today}
                  divided={i < data.overdue.length - 1}
                  onPress={openItem}
                  after={
                    <MoveButtons
                      id={task.item.id}
                      title={task.item.title}
                      today={data.today}
                      onMoved={moved}
                    />
                  }
                />
              ))}
            </SectionCard>
          )}
          <SectionCard
            title={t("today.routines")}
            aside={
              <>
                {data.routines.length === 0 ? null : (
                  <Text variant="small" tone="muted" numeric>
                    {t("today.routinesDone", { done: routinesDone, total: data.routines.length })}
                  </Text>
                )}
                <View style={{ marginLeft: "auto" }}>
                  <Button
                    title={t("today.allRoutines")}
                    variant="quiet"
                    size="sm"
                    onPress={() => {
                      open("/routines");
                    }}
                  />
                </View>
              </>
            }
          >
            {data.routines.length === 0 ? (
              <EmptyLine text={t("today.noRoutines")} />
            ) : (
              data.routines.map((routine, i) => (
                <RoutineRow
                  key={routine.item.id}
                  routine={routine}
                  divided={i < data.routines.length - 1}
                  onMarked={markedDay}
                />
              ))
            )}
          </SectionCard>
          <SectionCard title={t("today.resume")}>
            {data.resume.length === 0 ? (
              <EmptyLine text={t("today.noResume")} />
            ) : (
              data.resume.map((entry, i) => (
                <ItemRow
                  key={entry.item.id}
                  item={entry.item}
                  line={entry.line}
                  today={data.today}
                  go
                  divided={i < data.resume.length - 1}
                  onPress={openItem}
                />
              ))
            )}
          </SectionCard>
          <SectionCard
            title={t("today.forgotten", { count: data.forgotten_days })}
            aside={
              <>
                <View style={{ marginLeft: "auto" }}>
                  <Button
                    title={t("today.threshold")}
                    variant="quiet"
                    size="sm"
                    onPress={() => {
                      setSettings(true);
                    }}
                  />
                </View>
              </>
            }
          >
            {data.forgotten.length === 0 ? (
              <EmptyLine text={t("today.noForgotten")} />
            ) : (
              data.forgotten.map((item, i) => (
                <ItemRow
                  key={item.id}
                  item={item}
                  today={data.today}
                  divided={i < data.forgotten.length - 1}
                  onPress={openItem}
                />
              ))
            )}
          </SectionCard>
        </View>
        <View style={{ flexGrow: 1, flexShrink: 1, flexBasis: 300, minWidth: 0, gap: 24 }}>
          <WrappedCards />
          {data.session === null ? (
            <FocusCard
              onStart={() => {
                open("/session?personal=1");
              }}
            />
          ) : (
            <SessionGlanceCard
              glance={data.session}
              onPress={() => {
                open("/session?personal=1");
              }}
            />
          )}
          <SectionCard title={t("today.next")}>
            {data.upcoming.length === 0 ? (
              <EmptyNext
                icon="calendar"
                title={t("today.noUpcoming")}
                hint={t("today.noUpcomingHint")}
                action={t("today.planTask")}
                divided
                onAction={() => {
                  create.open("task");
                }}
              />
            ) : (
              <>
                <SubHeading text={t("today.upcoming")} />
                {data.upcoming.map((task) => (
                  <TaskRow
                    key={task.item.id}
                    task={task}
                    today={data.today}
                    divided
                    onPress={openItem}
                  />
                ))}
              </>
            )}
            {data.goals.length === 0 ? (
              <EmptyNext
                icon="goal"
                title={t("today.noGoals")}
                hint={t("today.noGoalsHint")}
                action={t("today.createGoal")}
                divided={false}
                onAction={() => {
                  create.open("goal");
                }}
              />
            ) : (
              <>
                <SubHeading text={t("today.goals")} />
                {data.goals.map((goal, i) => (
                  <GoalRow
                    key={goal.item.id}
                    goal={goal}
                    divided={i < data.goals.length - 1}
                    onPress={openItem}
                  />
                ))}
              </>
            )}
          </SectionCard>
          <ModuleWidgets />
        </View>
      </View>
      <ThresholdSheet
        visible={settings}
        current={data.forgotten_days}
        onClose={() => {
          setSettings(false);
        }}
        onSaved={() => {
          setSettings(false);
          void client.invalidateQueries({ queryKey: ["today"] });
        }}
      />
    </Screen>
  );
}

/** Date, greeting, the day in one sentence and the progress ring (design: Bugün, top). */
function TodayHeader({ day, data }: { day: string; data: Today | undefined }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const { state } = useSession();
  const wide = useWindowDimensions().width >= WIDE;
  const part = greetingOf(new Date().getHours());
  const name = state.status === "signedIn" ? firstName(state.user.display_name) : "";
  const weekdays = t("today.weekdays", { returnObjects: true }) as readonly string[];
  const months = t("today.months", { returnObjects: true }) as readonly string[];
  const summary = data === undefined ? null : summaryOf(data);
  const progress = data === undefined ? null : dayProgress(data);
  const hint =
    progress === null
      ? null
      : progress.total === 0
        ? t("today.progressHint.empty")
        : progress.done === progress.total
          ? t("today.progressHint.done")
          : progress.done === 0
            ? t("today.progressHint.start")
            : t("today.progressHint.going");
  return (
    <View
      className="flex-row flex-wrap items-end justify-between"
      style={{ gap: 24, paddingTop: wide ? 40 : 16, marginBottom: 12 }}
    >
      <View style={{ gap: 8, maxWidth: 640, flexShrink: 1 }}>
        <View className="flex-row items-center" style={{ gap: 8 }}>
          <Icon icon={part === "evening" ? "evening" : "today"} size={18} color={c["ink-muted"]} />
          <Text variant="small" weight={500} tone="muted">
            {longDay(day, weekdays, months)}
          </Text>
        </View>
        <Text variant={wide ? "display" : "page"}>
          {t(`today.greeting.${part}`, { name }).replace(/,\s*$/, "")}
        </Text>
        {summary === null ? null : (
          <Text tone="muted" style={{ fontSize: wide ? 17 : 15, lineHeight: wide ? 26 : 22 }}>
            {t(`today.summary.${summary.kind}`, {
              routines: summary.routines,
              tasks: summary.tasks,
            })}
          </Text>
        )}
      </View>
      {progress === null ? null : (
        <View
          className="flex-row items-center"
          style={{
            gap: 16,
            backgroundColor: c.surface,
            borderWidth: 1,
            borderColor: c.border,
            borderRadius: 16,
            paddingVertical: 14,
            paddingLeft: 14,
            paddingRight: 20,
            flexGrow: wide ? 0 : 1,
          }}
        >
          <ProgressRing done={progress.done} total={progress.total} />
          <View>
            <Text weight={600}>{t("today.progress")}</Text>
            <Text variant="small" tone="muted">
              {hint}
            </Text>
          </View>
        </View>
      )}
    </View>
  );
}

/**
 * Quick add (PRD H7): Enter opens the new task window with the typed title. Nothing is parsed.
 * While Today is shown, "N" focuses this field instead of opening the window.
 */
function QuickAdd({ onSubmit }: { onSubmit: (title: string) => void }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const fx = useEffects();
  const create = useCreate();
  const wide = useWindowDimensions().width >= WIDE;
  const input = useRef<ComponentRef<typeof TextInput>>(null);
  const [text, setText] = useState("");
  useFocusEffect(
    useCallback(
      () =>
        create.claimShortcut(() => {
          input.current?.focus();
        }),
      [create],
    ),
  );
  const submit = () => {
    const title = text.trim();
    if (title === "") return;
    setText("");
    onSubmit(title);
  };
  return (
    <View
      className="flex-row items-center"
      style={{
        gap: 12,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 16,
        paddingVertical: 10,
        paddingLeft: 10,
        paddingRight: 12,
        boxShadow: fx.shadowCard,
      }}
    >
      <View
        aria-hidden
        className="items-center justify-center"
        style={{ width: 44, height: 44, borderRadius: 12, backgroundColor: c["primary-soft"] }}
      >
        <Icon icon="add" size={20} strokeWidth={2} color={c.primary} />
      </View>
      <TextInput
        ref={input}
        testID="today-quick-add"
        accessibilityLabel={t("today.quickAdd")}
        accessibilityHint={t("today.quickAddHint")}
        placeholder={t("today.quickAddPlaceholder")}
        placeholderTextColor={c["ink-subtle"]}
        value={text}
        onChangeText={setText}
        onSubmitEditing={submit}
        returnKeyType="done"
        submitBehavior="submit"
        className="font-body"
        style={[
          { flex: 1, minWidth: 0, height: 44, fontSize: 16, color: c.ink },
          Platform.OS === "web" ? ({ outlineStyle: "none" } as object) : null,
        ]}
      />
      {Platform.OS === "web" && wide ? (
        <View
          aria-hidden
          style={{
            borderWidth: 1,
            borderColor: c.border,
            borderRadius: 6,
            paddingHorizontal: 7,
            paddingVertical: 2,
          }}
        >
          <Text variant="meta" weight={600} tone="muted">
            {t("today.enter")}
          </Text>
        </View>
      ) : null}
    </View>
  );
}

/** A small count or state beside a section title (design: "Dünden kaldı"). */
function Pill({ children }: { children: string }) {
  const c = themes[useScheme()];
  return (
    <View
      style={{
        backgroundColor: c["danger-soft"],
        borderRadius: 999,
        paddingHorizontal: 10,
        paddingVertical: 2,
      }}
    >
      <Text variant="meta" weight={600} tone="danger">
        {children}
      </Text>
    </View>
  );
}

function EmptyLine({ text }: { text: string }) {
  return (
    <Text tone="muted" style={{ paddingVertical: 12 }}>
      {text}
    </Text>
  );
}

function SubHeading({ text }: { text: string }) {
  return (
    <Text variant="eyebrow" tone="subtle" style={{ paddingTop: 8 }}>
      {text}
    </Text>
  );
}

/** An overdue task's own buttons: move it to today, or a day later (PRD H2, design: Bugün). */
function MoveButtons({
  id,
  title,
  today,
  onMoved,
}: {
  id: string;
  title: string;
  today: string;
  onMoved: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const move = useIdempotentMutation<Task, string>(
    (due, idempotencyKey) => api.tasks.update(id, { due_date: due }, { idempotencyKey }),
    { onSuccess: onMoved },
  );
  return (
    <>
      <Button
        title={t("today.moveToday")}
        accessibilityLabel={t("today.moveTodayOf", { title })}
        variant="secondary"
        size="dense"
        leading={<Icon icon="today" size={16} color={c.ink} />}
        disabled={move.isPending}
        onPress={() => {
          move.mutate(today);
        }}
      />
      <Button
        title={t("today.postpone")}
        accessibilityLabel={t("today.postponeOf", { title })}
        variant="quiet"
        size="dense"
        disabled={move.isPending}
        onPress={() => {
          move.mutate(addDays(today, 1));
        }}
      />
      {move.isError ? (
        <Text variant="meta" tone="danger" accessibilityRole="alert">
          {t("today.moveFailed")}
        </Text>
      ) : null}
    </>
  );
}

/** "Odaklanmaya hazır mısın?": starts a personal work session (PRD H6, design: Bugün). */
function FocusCard({ onStart }: { onStart: () => void }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  return (
    <View
      style={{
        backgroundColor: c["primary-soft"],
        borderRadius: 16,
        paddingTop: 20,
        paddingHorizontal: 24,
        paddingBottom: 24,
        gap: 14,
      }}
    >
      <View style={{ gap: 4 }}>
        <Text variant="section" tone="inherit" style={{ color: c["primary-ink-strong"] }}>
          {t("today.focus")}
        </Text>
        <Text variant="small" tone="inherit" style={{ color: c["primary-ink"] }}>
          {t("today.focusHint")}
        </Text>
      </View>
      <Button
        title={t("today.focusStart")}
        leading={<Icon icon="session" size={18} color={c["on-primary"]} />}
        onPress={onStart}
      />
    </View>
  );
}

/** Today's occurrence of a routine, marked right here with "+1" (H1). */
function RoutineRow({
  routine,
  divided,
  onMarked,
}: {
  routine: RoutineToday;
  divided: boolean;
  onMarked: (routineId: string, day: RoutineDay) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const id = routine.item.id;
  const { day } = routine;
  const doneToast = useDoneToast();
  const mark = useIdempotentMutation<RoutineDay, TrackerAmount[] | undefined>(
    (entries, idempotencyKey) =>
      api.routines.complete(id, { date: day.date, entries }, { idempotencyKey }),
    {
      onSuccess: (next) => {
        onMarked(id, next);
        doneToast(t("routines.marked", { title: routine.item.title }), () => {
          undo.mutate(undefined);
        });
      },
    },
  );
  const amounts = useTrackerAmounts(id, (_, entries) => {
    mark.mutate(entries);
  });
  const undo = useIdempotentMutation<RoutineDay, undefined>(
    (_, idempotencyKey) => api.routines.undo(id, day.date, { idempotencyKey }),
    {
      onSuccess: (next) => {
        onMarked(id, next);
      },
    },
  );
  const busy = mark.isPending || undo.isPending;
  const dots = day.target <= MAX_DOTS ? day.target : 0;
  return (
    <View
      style={{
        paddingVertical: 14,
        borderBottomWidth: divided ? 1 : 0,
        borderBottomColor: c.divider,
        gap: 4,
      }}
    >
      {amounts.sheet}
      <View className="flex-row items-center" style={{ gap: 12 }}>
        <View className="flex-1" style={{ gap: 8 }}>
          <Text variant="item" numberOfLines={2}>
            {routine.item.title}
          </Text>
          <View className="flex-row flex-wrap items-center" style={{ gap: 10 }}>
            {dots === 0 ? null : (
              <View
                role="img"
                aria-label={t("today.routineDots", { done: day.done, target: day.target })}
                accessibilityLabel={t("today.routineDots", { done: day.done, target: day.target })}
                className="flex-row"
                style={{ gap: 4 }}
              >
                {Array.from({ length: dots }, (_, i) => (
                  <View
                    key={i}
                    style={{
                      width: dots > 6 ? 16 : 28,
                      height: 6,
                      borderRadius: 999,
                      backgroundColor: i < day.done ? c.primary : c["segmented-bg"],
                    }}
                  />
                ))}
              </View>
            )}
            <Text
              variant="meta"
              weight={day.complete ? 600 : 400}
              tone={day.complete ? "primary" : "muted"}
              numeric
            >
              {day.complete
                ? t("today.routineDone", { done: day.done, target: day.target })
                : t("today.routineProgress", { done: day.done, target: day.target })}
            </Text>
          </View>
        </View>
        {day.done > 0 ? (
          <IconButton
            icon="undo"
            label={t("today.undo")}
            accessibilityLabel={t("today.undoOf", { title: routine.item.title })}
            disabled={busy}
            onPress={() => {
              undo.mutate(undefined);
            }}
          />
        ) : null}
        <Button
          title={t("today.mark")}
          accessibilityLabel={t("today.markOf", { title: routine.item.title })}
          variant={day.complete ? "secondary" : "soft"}
          disabled={busy}
          onPress={() => {
            amounts.start(day.date);
          }}
        />
      </View>
      {mark.isError || undo.isError ? (
        <Text variant="meta" tone="danger" accessibilityRole="alert">
          {t("today.markFailed")}
        </Text>
      ) : null}
    </View>
  );
}

/** The forgotten threshold (H4): whole days, 1 to 365. */
function ThresholdSheet({
  visible,
  current,
  onClose,
  onSaved,
}: {
  visible: boolean;
  current: number;
  onClose: () => void;
  onSaved: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [draft, setDraft] = useState(String(current));
  const [invalid, setInvalid] = useState(false);
  const save = useIdempotentMutation<HomePreferences, number>(
    (days, idempotencyKey) =>
      api.today.setPreferences({ forgotten_days: days }, { idempotencyKey }),
    { onSuccess: onSaved },
  );
  const submit = () => {
    const days = parseThreshold(draft);
    if (days === null) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    save.mutate(days);
  };
  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("today.thresholdTitle")}
      closeLabel={t("tags.close")}
    >
      <View className="gap-3">
        <Text tone="muted">{t("today.thresholdHint")}</Text>
        <Input
          label={t("today.thresholdLabel")}
          value={draft}
          keyboardType="number-pad"
          maxLength={3}
          error={invalid ? t("today.thresholdInvalid") : undefined}
          onChangeText={setDraft}
          onSubmitEditing={submit}
        />
        {save.isError ? <Text tone="danger">{t("today.saveFailed")}</Text> : null}
        <View className="self-start">
          <Button
            title={t("today.save")}
            loading={save.isPending}
            disabled={save.isPending}
            onPress={submit}
          />
        </View>
      </View>
    </Sheet>
  );
}
