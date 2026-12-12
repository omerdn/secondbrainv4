import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { InvitationAnswer, Notification, WeeklySummary } from "@secondbrain/api-types";
import {
  Button,
  Card,
  EmptyState,
  Icon,
  IconButton,
  SegmentedControl,
  Text,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import type { TFunction } from "i18next";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { formatMoment, useDateFormat } from "@/lib/dates";
import { Screen } from "@/features/shell";
import { useOpenItem, useOpenPath } from "@/lib/detail";

import { notificationPath, notificationText } from "./content";
import { NOTIFICATIONS_KEY } from "./useUnreadCount";

type Tab = "unread" | "read";

/**
 * The in-app notification center (PRD BL1): newest first, live, read on press. Unread ones are
 * the main list; read ones move to the Read tab (BL4, T7.7.3).
 */
export function NotificationsScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const [tab, setTab] = useState<Tab>("unread");
  const list = useQuery({
    queryKey: [...NOTIFICATIONS_KEY, "list", tab],
    queryFn: () => api.notifications.list({ read: tab === "read" }),
  });
  const refresh = () => client.invalidateQueries({ queryKey: NOTIFICATIONS_KEY });
  const read = useIdempotentMutation<Notification, string>(
    (id, idempotencyKey) => api.notifications.read(id, { idempotencyKey }),
    { onSuccess: refresh },
  );
  const readAll = useIdempotentMutation<unknown, undefined>(
    (_, idempotencyKey) => api.notifications.readAll({ idempotencyKey }),
    { onSuccess: refresh },
  );
  const openPreferences = () => {
    const href = "/notifications/preferences" as Href;
    router.push(href);
  };

  return (
    <Screen title={t("nav.notifications")}>
      <View className="flex-row items-center gap-2">
        <View className="flex-1">
          <SegmentedControl
            label={t("nav.notifications")}
            segments={(["unread", "read"] as const).map((option) => ({
              value: option,
              label: t(`notifications.tabs.${option}`),
            }))}
            value={tab}
            onChange={setTab}
          />
        </View>
        <IconButton
          icon="readAll"
          label={t("notifications.readAll")}
          disabled={readAll.isPending || (list.data?.unread ?? 0) === 0}
          onPress={() => {
            readAll.mutate(undefined);
          }}
        />
        <IconButton
          icon="settings"
          label={t("notifications.preferences")}
          onPress={openPreferences}
        />
      </View>
      {list.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : list.isError ? (
        <EmptyState
          title={t("notifications.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void list.refetch();
            },
          }}
        />
      ) : list.data.notifications.length === 0 ? (
        tab === "unread" ? (
          <EmptyState
            framed
            icon={<Icon icon="notifications" />}
            title={t("notifications.empty")}
            description={t("notifications.emptyHint")}
          />
        ) : (
          <EmptyState
            framed
            icon={<Icon icon="notifications" />}
            title={t("notifications.readEmpty")}
          />
        )
      ) : (
        <View className="gap-2">
          {list.data.notifications.map((notification) => (
            <NotificationRow
              key={notification.id}
              notification={notification}
              onRead={() => {
                if (notification.read_at === null) read.mutate(notification.id);
              }}
              onChanged={refresh}
            />
          ))}
        </View>
      )}
    </Screen>
  );
}

type Payload = Notification["payload"];
type InvitationPayload = Extract<Payload, { type: "invitation" }>;

function NotificationRow({
  notification,
  onRead,
  onChanged,
}: {
  notification: Notification;
  onRead: () => void;
  onChanged: () => Promise<void>;
}) {
  const { t, i18n } = useTranslation();
  const openPath = useOpenPath();
  const dateFormat = useDateFormat();
  const { payload } = notification;
  const unread = notification.read_at === null;
  const text = notificationText(payload, t, i18n.language);
  const when = formatMoment(notification.created_at, dateFormat, i18n.language);
  const press = () => {
    onRead();
    const path = notificationPath(payload);
    // UX3: an item's detail opens over the notification center.
    if (path !== null) openPath(path);
  };
  return (
    <Card className="gap-2" style={{ paddingVertical: 16, paddingHorizontal: 20 }}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={unread ? t("notifications.unreadLabel", { text }) : text}
        onPress={press}
        className="gap-1"
      >
        <View className="flex-row items-center gap-2">
          {unread ? <View testID="unread-dot" className="h-2 w-2 rounded-full bg-primary" /> : null}
          <Text weight={unread ? 600 : 400} className="flex-1">
            {text}
          </Text>
        </View>
        <Text variant="meta" tone="muted">
          {when}
        </Text>
      </Pressable>
      {payload.type === "invitation" ? (
        <InvitationActions payload={payload} onRead={onRead} onChanged={onChanged} />
      ) : null}
      {payload.type === "weekly_summary" ? <WeeklySummaryLines summary={payload} /> : null}
      {payload.type === "goal_access_request" ? (
        <GoalAccessActions
          requestId={payload.request_id}
          answered={payload.answer}
          onRead={onRead}
          onChanged={onChanged}
        />
      ) : null}
      {payload.type === "team_invitation" ? (
        <TeamInvitationActions
          teamId={payload.team_id}
          answered={payload.answer}
          onRead={onRead}
          onChanged={onChanged}
        />
      ) : null}
    </Card>
  );
}

/** The item's owner lets someone on a goal see it, or not (D10). */
function GoalAccessActions({
  requestId,
  answered: stored,
  onRead,
  onChanged,
}: {
  requestId: string;
  answered: InvitationAnswer | undefined;
  onRead: () => void;
  onChanged: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [local, setLocal] = useState<InvitationAnswer | null>(null);
  const answer = useIdempotentMutation<unknown, "accept" | "decline">(
    (choice, idempotencyKey) =>
      choice === "accept"
        ? api.goals.acceptAccess(requestId, { idempotencyKey })
        : api.goals.declineAccess(requestId, { idempotencyKey }),
    {
      onSuccess: async (_, choice) => {
        setLocal(choice === "accept" ? "accepted" : "declined");
        onRead();
        await onChanged();
      },
    },
  );
  const answered = local ?? stored;
  if (answered !== undefined) {
    return (
      <Text tone="muted">
        {answered === "accepted"
          ? t("notifications.goalAccessAccepted")
          : t("notifications.answered.declined")}
      </Text>
    );
  }
  return (
    <>
      <View className="flex-row gap-2">
        <Button
          title={t("notifications.allow")}
          size="sm"
          disabled={answer.isPending}
          onPress={() => {
            answer.mutate("accept");
          }}
        />
        <Button
          title={t("notifications.decline")}
          variant="ghost"
          size="sm"
          disabled={answer.isPending}
          onPress={() => {
            answer.mutate("decline");
          }}
        />
      </View>
      {answer.isError ? <Text tone="danger">{t("notifications.answerFailed")}</Text> : null}
    </>
  );
}

/** Join or decline a team from its invitation (TK2). */
function TeamInvitationActions({
  teamId,
  answered: stored,
  onRead,
  onChanged,
}: {
  teamId: string;
  answered: InvitationAnswer | undefined;
  onRead: () => void;
  onChanged: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [local, setLocal] = useState<InvitationAnswer | null>(null);
  const answer = useIdempotentMutation<unknown, "join" | "decline">(
    (choice, idempotencyKey) =>
      choice === "join"
        ? api.teams.join(teamId, { idempotencyKey })
        : api.teams.decline(teamId, { idempotencyKey }),
    {
      onSuccess: async (_, choice) => {
        setLocal(choice === "join" ? "accepted" : "declined");
        onRead();
        await onChanged();
      },
    },
  );
  const answered = local ?? stored;
  if (answered !== undefined) {
    return (
      <Text tone="muted">
        {answered === "accepted"
          ? t("notifications.teamJoined")
          : t("notifications.answered.declined")}
      </Text>
    );
  }
  return (
    <>
      <View className="flex-row gap-2">
        <Button
          title={t("notifications.accept")}
          size="sm"
          disabled={answer.isPending}
          onPress={() => {
            answer.mutate("join");
          }}
        />
        <Button
          title={t("notifications.decline")}
          variant="ghost"
          size="sm"
          disabled={answer.isPending}
          onPress={() => {
            answer.mutate("decline");
          }}
        />
      </View>
      {answer.isError ? <Text tone="danger">{t("notifications.answerFailed")}</Text> : null}
    </>
  );
}

/** Minutes as "1 sa 35 dk" / "1 h 35 min". */
export function durationText(minutes: number, t: TFunction): string {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return t("notifications.summary.minutes", { count: rest });
  if (rest === 0) return t("notifications.summary.hours", { count: hours });
  return `${t("notifications.summary.hours", { count: hours })} ${t("notifications.summary.minutes", { count: rest })}`;
}

/** The weekly summary's parts (OZ1); empty parts are left out. */
function WeeklySummaryLines({ summary }: { summary: WeeklySummary }) {
  const { t } = useTranslation();
  return (
    <View className="gap-2">
      {summary.routines.length > 0 ? (
        <View className="gap-0.5">
          <Text variant="small" weight={600}>
            {t("notifications.summary.routines")}
          </Text>
          {summary.routines.map((r) => (
            <Text key={r.routine_id} tone="muted">
              {t("notifications.summary.routine", {
                title: r.title,
                done: r.done_days,
                due: r.scheduled_days,
              })}
              {r.streak > 0 ? ` · ${t("notifications.summary.streak", { count: r.streak })}` : ""}
            </Text>
          ))}
        </View>
      ) : null}
      {summary.goals.length > 0 ? (
        <View className="gap-0.5">
          <Text variant="small" weight={600}>
            {t("notifications.summary.goals")}
          </Text>
          {summary.goals.map((g) => (
            <Text key={g.goal_id} tone="muted">
              {t("notifications.summary.goal", {
                title: g.title,
                actual: g.actual_percent,
                expected: g.expected_percent,
              })}
            </Text>
          ))}
        </View>
      ) : null}
      {summary.sessions.length > 0 ? (
        <View className="gap-0.5">
          <Text variant="small" weight={600}>
            {t("notifications.summary.sessions", {
              total: durationText(summary.work_minutes, t),
            })}
          </Text>
          {summary.sessions.map((s) => (
            <Text key={s.item_id ?? s.title} tone="muted">
              {`${s.title}: ${durationText(s.minutes, t)}`}
            </Text>
          ))}
        </View>
      ) : null}
      {summary.forgotten.length > 0 ? (
        <View className="gap-0.5">
          <Text variant="small" weight={600}>
            {t("notifications.summary.forgotten")}
          </Text>
          {summary.forgotten.map((title) => (
            <Text key={title} tone="muted">
              {title}
            </Text>
          ))}
        </View>
      ) : null}
    </View>
  );
}

/** Accept or decline an invitation from its notification (G5). */
function InvitationActions({
  payload,
  onRead,
  onChanged,
}: {
  payload: InvitationPayload;
  onRead: () => void;
  onChanged: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const openItem = useOpenItem();
  const [local, setLocal] = useState<InvitationAnswer | null>(null);
  const answer = useIdempotentMutation<unknown, "accept" | "decline">(
    (choice, idempotencyKey) =>
      choice === "accept"
        ? api.invitations.accept(payload.invitation_id, { idempotencyKey })
        : api.invitations.decline(payload.invitation_id, { idempotencyKey }),
    {
      onSuccess: async (_, choice) => {
        setLocal(choice === "accept" ? "accepted" : "declined");
        onRead();
        await onChanged();
        if (choice === "accept") {
          openItem(payload.item_kind, payload.item_id);
        }
      },
    },
  );
  // BL4: an answered invitation shows its answer instead of the buttons.
  const answered = local ?? payload.answer;
  if (answered !== undefined) {
    return <Text tone="muted">{t(`notifications.answered.${answered}`)}</Text>;
  }
  return (
    <>
      <View className="flex-row gap-2">
        <Button
          title={t("notifications.accept")}
          size="sm"
          disabled={answer.isPending}
          onPress={() => {
            answer.mutate("accept");
          }}
        />
        <Button
          title={t("notifications.decline")}
          variant="ghost"
          size="sm"
          disabled={answer.isPending}
          onPress={() => {
            answer.mutate("decline");
          }}
        />
      </View>
      {answer.isError ? (
        <Text variant="meta" tone="danger">
          {t("notifications.answerFailed")}
        </Text>
      ) : null}
    </>
  );
}
