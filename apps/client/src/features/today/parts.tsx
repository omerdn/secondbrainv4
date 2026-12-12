import type { ActiveGoal, DueTask, Item, ResumeItem } from "@secondbrain/api-types";
import {
  Icon,
  type IconMeaning,
  type DesignColorName,
  StatePressable,
  Text,
  themes,
  useEffects,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";
import Svg, { Circle } from "react-native-svg";

import { TaskRing } from "@/lib/complete-task";
import { navItem } from "@/lib/shortcuts";
import { kindLabel, StatusLineText } from "@/lib/items";

import { daysFrom, percent } from "./model";

/** A section card of Today (design: 16 px corners, 20/24 padding, hairline shadow). */
export function SectionCard({
  title,
  aside,
  testID,
  children,
}: {
  title: string;
  /** Beside the title: a count, a badge, a link. */
  aside?: ReactNode;
  testID?: string;
  children: ReactNode;
}) {
  const c = themes[useScheme()];
  const fx = useEffects();
  return (
    <View
      testID={testID}
      style={{
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 16,
        paddingTop: 20,
        paddingHorizontal: 24,
        paddingBottom: 12,
        boxShadow: fx.shadowCard,
      }}
    >
      <View className="flex-row flex-wrap items-center" style={{ gap: 10, marginBottom: 4 }}>
        <Text variant="section">{title}</Text>
        {aside}
      </View>
      {children}
    </View>
  );
}

/** The hero ring: done of total, drawn as an arc (design: 60 px, 7 px stroke). */
export function ProgressRing({ done, total }: { done: number; total: number }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const r = 25;
  const length = 2 * Math.PI * r;
  const share = total === 0 ? 0 : Math.min(1, done / total);
  return (
    <View
      role="img"
      aria-label={t("today.progressOf", { done, total })}
      accessibilityLabel={t("today.progressOf", { done, total })}
      style={{ width: 60, height: 60 }}
    >
      <Svg width={60} height={60} viewBox="0 0 60 60">
        <Circle cx={30} cy={30} r={r} fill="none" stroke={c["segmented-bg"]} strokeWidth={7} />
        {share > 0 ? (
          <Circle
            cx={30}
            cy={30}
            r={r}
            fill="none"
            stroke={c.primary}
            strokeWidth={7}
            strokeLinecap="round"
            strokeDasharray={`${share * length} ${length}`}
            transform="rotate(-90 30 30)"
          />
        ) : null}
      </Svg>
      <View className="absolute inset-0 items-center justify-center">
        <Text variant="item" weight={700} numeric>
          {`${done}/${total}`}
        </Text>
      </View>
    </View>
  );
}

/**
 * A pressable row inside a section card: hover tints it, the row opens the item. `after` holds
 * the row's own buttons, outside the link so each stays a separate control.
 */
function RowLink({
  item,
  label,
  onPress,
  divided,
  before,
  after,
  children,
}: {
  item: Item;
  label: string;
  onPress: () => void;
  divided: boolean;
  /** A control in front of the link; not part of it. */
  before?: ReactNode;
  after?: ReactNode;
  children: ReactNode;
}) {
  const c = themes[useScheme()];
  const divider = {
    borderBottomWidth: divided ? 1 : 0,
    borderBottomColor: c.divider,
  };
  const grow = { flexGrow: 1, flexShrink: 1, flexBasis: 240 };
  const link = (
    <StatePressable
      {...navItem(item.kind, item.id)}
      accessibilityRole="link"
      accessibilityLabel={label}
      onPress={onPress}
      className="flex-row items-center"
      style={({ hovered, pressed }) => ({
        gap: 14,
        paddingVertical: 12,
        paddingHorizontal: 8,
        marginHorizontal: -8,
        borderRadius: 12,
        ...(before !== undefined ? { flex: 1 } : after === undefined ? divider : grow),
        backgroundColor: pressed ? c["surface-2"] : hovered ? c["surface-hover"] : "transparent",
        ...webTransition(),
      })}
    >
      {children}
    </StatePressable>
  );
  const row =
    before === undefined ? (
      link
    ) : (
      <View className="flex-row items-center" style={after === undefined ? divider : grow}>
        {before}
        {link}
      </View>
    );
  if (after === undefined) return row;
  return (
    <View className="flex-row flex-wrap items-center" style={{ columnGap: 16, ...divider }}>
      {row}
      <View className="flex-row items-center" style={{ gap: 4, paddingBottom: 4 }}>
        {after}
      </View>
    </View>
  );
}

/** When a task is due, in the design's voice: "Dün bitecekti", never "1 gün gecikti" (UX15). */
export function useDueText(today: string, due: string): { text: string; late: boolean } {
  const { t } = useTranslation();
  const days = daysFrom(today, due);
  const text =
    days === -1
      ? t("today.dueYesterday")
      : days < 0
        ? t("today.dueAgo", { count: -days })
        : days === 0
          ? t("today.dueToday")
          : days === 1
            ? t("today.dueTomorrow")
            : t("today.dueIn", { count: days });
  return { text, late: days < 0 };
}

/** A task with its due line and steps (H2). Overdue rows carry the red ring of a late task. */
export function TaskRow({
  task,
  today,
  divided,
  after,
  onPress,
}: {
  task: DueTask;
  today: string;
  divided: boolean;
  /** The row's own buttons (overdue: move to today, postpone). */
  after?: ReactNode;
  onPress: (item: Item) => void;
}) {
  const { t } = useTranslation();
  const due = useDueText(today, task.due_date);
  return (
    <RowLink
      item={task.item}
      label={task.item.title}
      divided={divided}
      before={
        <TaskRing
          id={task.item.id}
          title={task.item.title}
          done={task.total > 0 && task.done === task.total}
          late={due.late}
          size={22}
        />
      }
      after={after}
      onPress={() => {
        onPress(task.item);
      }}
    >
      <View className="flex-1">
        <Text variant="item" numberOfLines={2}>
          {task.item.title}
        </Text>
        <Text variant="meta" weight={400} tone="muted">
          {`${due.text} · ${t("today.subtasks", { done: task.done, total: task.total })}`}
        </Text>
      </View>
    </RowLink>
  );
}

/** An active goal with its actual progress and pace (H3). */
export function GoalRow({
  goal,
  divided,
  onPress,
}: {
  goal: ActiveGoal;
  divided: boolean;
  onPress: (item: Item) => void;
}) {
  const { t } = useTranslation();
  return (
    <RowLink
      item={goal.item}
      label={goal.item.title}
      divided={divided}
      onPress={() => {
        onPress(goal.item);
      }}
    >
      <KindTile kind="goal" size={36} />
      <View className="flex-1">
        <Text variant="item" numberOfLines={2}>
          {goal.item.title}
        </Text>
        <Text variant="meta" weight={400} tone="muted" numeric>
          {t("today.goalLine", { actual: percent(goal.actual), pace: percent(goal.pace) })}
        </Text>
      </View>
    </RowLink>
  );
}

const kindLook: Record<string, { icon: IconMeaning; bg: DesignColorName; fg: DesignColorName }> = {
  task: { icon: "task", bg: "type-gorev-soft", fg: "type-gorev" },
  routine: { icon: "routine", bg: "type-rutin-soft", fg: "type-rutin" },
  goal: { icon: "goal", bg: "type-hedef-soft", fg: "type-hedef" },
  page: { icon: "page", bg: "type-not-soft", fg: "type-not" },
  notebook: { icon: "notebook", bg: "type-not-soft", fg: "type-not" },
  tracker: { icon: "tracker", bg: "primary-soft", fg: "primary-ink" },
};
const moduleLook = { icon: "module" as const, bg: "surface-2" as const, fg: "ink-muted" as const };

/** The kind's tile (design: 40 px, 12 px corners, the kind's soft color). */
export function KindTile({ kind, size = 40 }: { kind: string; size?: number }) {
  const c = themes[useScheme()];
  const look = kindLook[kind] ?? moduleLook;
  return (
    <View
      aria-hidden
      className="items-center justify-center"
      style={{
        width: size,
        height: size,
        borderRadius: size >= 40 ? 12 : 10,
        backgroundColor: c[look.bg],
      }}
    >
      <Icon icon={look.icon} size={18} color={c[look.fg]} />
    </View>
  );
}

/** An item with its kind and, for Resume, its last status line and "Devam et" (H5, H4). */
export function ItemRow({
  item,
  today,
  line,
  go,
  divided,
  onPress,
}: {
  item: Item;
  today: string;
  line?: ResumeItem["line"];
  /** Shows "Devam et →" (Resume). */
  go?: boolean;
  divided: boolean;
  onPress: (item: Item) => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const look = kindLook[item.kind] ?? moduleLook;
  return (
    <RowLink
      item={item}
      label={item.title}
      divided={divided}
      onPress={() => {
        onPress(item);
      }}
    >
      <KindTile kind={item.kind} />
      <View className="flex-1">
        <Text variant="eyebrow" tone="inherit" style={{ color: c[look.fg], letterSpacing: 0.48 }}>
          {t(`items.kinds.${kindLabel(item.kind)}`)}
        </Text>
        <Text variant="item" numberOfLines={2}>
          {item.title}
        </Text>
        {line === undefined || line === null ? null : <StatusLineText line={line} today={today} />}
      </View>
      {go === true ? (
        <View className="flex-row items-center" style={{ gap: 6 }}>
          <Text variant="small" weight={600} tone="primary">
            {t("today.resumeGo")}
          </Text>
          <Icon icon="moveRight" size={16} strokeWidth={2} color={c.primary} />
        </View>
      ) : null}
    </RowLink>
  );
}

/** An empty line of "Sırada ne var?": what is missing, why, and one next step (UX15). */
export function EmptyNext({
  icon,
  title,
  hint,
  action,
  onAction,
  divided,
}: {
  icon: IconMeaning;
  title: string;
  hint: string;
  action: string;
  onAction: () => void;
  divided: boolean;
}) {
  const c = themes[useScheme()];
  return (
    <View
      className="flex-row"
      style={{
        gap: 12,
        paddingVertical: 10,
        borderBottomWidth: divided ? 1 : 0,
        borderBottomColor: c.divider,
      }}
    >
      <View
        aria-hidden
        className="items-center justify-center"
        style={{ width: 36, height: 36, borderRadius: 10, backgroundColor: c["surface-2"] }}
      >
        <Icon icon={icon} size={18} color={c["ink-muted"]} />
      </View>
      <View className="flex-1" style={{ gap: 2 }}>
        <Text weight={600}>{title}</Text>
        <Text variant="small" tone="muted">
          {hint}
        </Text>
        <StatePressable
          accessibilityRole="button"
          accessibilityLabel={action}
          onPress={onAction}
          hitSlop={8}
          className="self-start"
          style={({ hovered }) => ({ paddingVertical: 4, opacity: hovered ? 0.8 : 1 })}
        >
          <Text variant="small" weight={600} tone="primary">
            {action}
          </Text>
        </StatePressable>
      </View>
    </View>
  );
}
