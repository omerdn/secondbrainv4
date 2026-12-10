import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Friend, WorkSession } from "@secondbrain/api-types";
import { Button, Card, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useServerEvent } from "@/connectivity";
import { useSession } from "@/features/auth";
import { FriendPicker } from "@/lib/people";

import { invitable, participantName } from "./model";

export const SHARED_KEY = ["sessions", "shared"] as const;
const INVITATIONS_KEY = ["sessions", "invitations"] as const;
const FRIENDS_KEY = ["friends", "list"] as const;

export const sharedHref = (id: string) => `/session?shared=${encodeURIComponent(id)}` as Href;

/** The caller's friends, shared with the friends screen's cache. */
export function useFriends() {
  const api = useApi();
  return useQuery({ queryKey: FRIENDS_KEY, queryFn: () => api.friends.list() });
}

export const personalHref = "/session?personal=1" as Href;
export const listHref = "/session" as Href;

/** The caller's personal open session, or `null`. */
const CURRENT_KEY = ["sessions", "current"] as const;

/**
 * The work session entry screen (PRD W10): the caller's open sessions, personal and shared, then
 * invitations to join; opening and joining start here, and each session opens on its own.
 */
export function SessionList() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const friends = useFriends();
  const current = useQuery({
    queryKey: CURRENT_KEY,
    queryFn: async () => {
      try {
        const session = await api.sessions.current();
        return session.open ? session : null;
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
  });
  const shared = useQuery({ queryKey: SHARED_KEY, queryFn: () => api.sessions.shared() });
  const invitations = useQuery({
    queryKey: INVITATIONS_KEY,
    queryFn: () => api.sessions.invitations(),
  });
  useServerEvent("session.invitation", () => {
    void client.invalidateQueries({ queryKey: INVITATIONS_KEY });
  });
  useServerEvent("session.timer", () => {
    void client.invalidateQueries({ queryKey: ["sessions"] });
  });
  const go = (session: WorkSession) => {
    void client.invalidateQueries({ queryKey: ["sessions"] });
    router.push(sharedHref(session.id));
  };
  const start = useIdempotentMutation<WorkSession, undefined>(
    (_, idempotencyKey) => api.sessions.openShared({}, { idempotencyKey }),
    { onSuccess: go },
  );
  const join = useIdempotentMutation<WorkSession, string>(
    (id, idempotencyKey) => api.sessions.join(id, {}, { idempotencyKey }),
    { onSuccess: go },
  );
  const names = friends.data ?? [];
  const labels = { you: t("sessions.shared.you"), someone: t("sessions.shared.someone") };
  const { state } = useSession();
  const me = state.status === "signedIn" ? state.user.id : null;
  const personal = current.data ?? null;
  const sessions = shared.data ?? [];
  const loading = current.isPending || shared.isPending;
  const stateOf = (session: WorkSession) => {
    const { timer } = session;
    const mode =
      timer.state === "stopped" || timer.mode === null
        ? t("sessions.stopped")
        : t(`sessions.modes.${timer.mode}`);
    return timer.state === "paused" ? `${mode} · ${t("sessions.paused")}` : mode;
  };
  return (
    <>
      <Card className="gap-3">
        <Text variant="heading">{t("sessions.list.title")}</Text>
        {loading ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : personal === null && sessions.length === 0 ? (
          <Text tone="muted">{t("sessions.list.empty")}</Text>
        ) : null}
        {personal === null ? null : (
          <View className="flex-row items-center justify-between gap-2 border-t border-border pt-2">
            <View className="flex-1 gap-0.5">
              <Text>{t("sessions.list.personal")}</Text>
              <Text variant="caption" tone="muted">
                {stateOf(personal)}
              </Text>
            </View>
            <Button
              title={t("sessions.shared.open")}
              accessibilityLabel={t("sessions.list.openPersonal")}
              size="sm"
              variant="secondary"
              onPress={() => {
                router.push(personalHref);
              }}
            />
          </View>
        )}
        {sessions.map((session) => {
          const people = session.participants
            .map((id) => participantName(id, me, names, labels))
            .join(", ");
          return (
            <View
              key={session.id}
              className="flex-row items-center justify-between gap-2 border-t border-border pt-2"
            >
              <View className="flex-1 gap-0.5">
                <Text>{t("sessions.shared.with", { names: people })}</Text>
                <Text variant="caption" tone="muted">
                  {stateOf(session)}
                </Text>
              </View>
              <Button
                title={t("sessions.shared.open")}
                accessibilityLabel={t("sessions.list.openShared", { names: people })}
                size="sm"
                variant="secondary"
                onPress={() => {
                  router.push(sharedHref(session.id));
                }}
              />
            </View>
          );
        })}
        <View className="flex-row flex-wrap gap-2 border-t border-border pt-3">
          {personal === null && !current.isPending ? (
            <Button
              title={t("sessions.list.startPersonal")}
              size="sm"
              onPress={() => {
                router.push(personalHref);
              }}
            />
          ) : null}
          <Button
            title={t("sessions.shared.start")}
            variant="secondary"
            size="sm"
            loading={start.isPending}
            disabled={names.length === 0}
            onPress={() => {
              start.mutate(undefined);
            }}
          />
        </View>
        {names.length === 0 && friends.isSuccess ? (
          <Text variant="caption" tone="muted">
            {t("sessions.shared.needFriends")}
          </Text>
        ) : null}
        {start.isError || join.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("sessions.saveFailed")}
          </Text>
        ) : null}
      </Card>
      {(invitations.data ?? []).length > 0 ? (
        <Card className="gap-3">
          <Text variant="heading">{t("sessions.shared.title")}</Text>
          <Text tone="muted">{t("sessions.shared.hint")}</Text>
          {(invitations.data ?? []).map((invitation) => {
            const from = participantName(invitation.invited_by, null, names, labels);
            return (
              <View key={invitation.session_id} className="gap-2 border-t border-border pt-2">
                <Text>{t("sessions.shared.invitedBy", { name: from })}</Text>
                <View className="self-start">
                  <Button
                    title={t("sessions.shared.join")}
                    accessibilityLabel={t("sessions.shared.joinOf", { name: from })}
                    size="sm"
                    loading={join.isPending}
                    onPress={() => {
                      join.mutate(invitation.session_id);
                    }}
                  />
                </View>
              </View>
            );
          })}
        </Card>
      ) : null}
    </>
  );
}

/** Who is in a shared session, and inviting friends who are not (W6, V1). */
export function Participants({ session, me }: { session: WorkSession; me: string | null }) {
  const { t } = useTranslation();
  const api = useApi();
  const friends = useFriends();
  // A fresh picker after each round of invitations.
  const [round, setRound] = useState(0);
  // Several friends at once (UX13); each invitation's key is derived from the round's.
  const invite = useIdempotentMutation<void, string[]>(
    async (userIds, idempotencyKey) => {
      const results = await Promise.allSettled(
        userIds.map((userId) =>
          api.sessions.invite(session.id, userId, {
            idempotencyKey: `${idempotencyKey}-${userId}`,
          }),
        ),
      );
      // Some may have gone through; the first failure says why.
      const failed = results.find((result) => result.status === "rejected");
      if (failed !== undefined) throw failed.reason as Error;
    },
    {
      onSettled: () => {
        setRound((r) => r + 1);
      },
    },
  );
  const names: readonly Friend[] = friends.data ?? [];
  const candidates = invitable(names, session.participants);
  const labels = { you: t("sessions.shared.you"), someone: t("sessions.shared.someone") };
  return (
    <Card className="gap-2">
      <Text variant="heading">{t("sessions.shared.participants")}</Text>
      {session.participants.map((id) => (
        <Text key={id}>{participantName(id, me, names, labels)}</Text>
      ))}
      {candidates.length > 0 ? (
        <View className="gap-2 border-t border-border pt-2">
          <Text variant="caption" tone="muted">
            {t("sessions.shared.inviteHint")}
          </Text>
          <FriendPicker
            key={round}
            friends={candidates}
            emptyText=""
            confirmLabel={t("sessions.shared.invite")}
            busy={invite.isPending}
            onConfirm={(chosen) => {
              invite.mutate(chosen.map((friend) => friend.user_id));
            }}
          />
        </View>
      ) : null}
      {invite.isSuccess ? (
        <Text tone="muted" accessibilityRole="alert">
          {t("sessions.shared.invited")}
        </Text>
      ) : invite.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("sessions.saveFailed")}
        </Text>
      ) : null}
    </Card>
  );
}
