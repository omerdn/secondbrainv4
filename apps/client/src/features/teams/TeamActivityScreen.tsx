import { useApi } from "@secondbrain/api-client/react";
import { Button, Card, EmptyState, TagChip, Text } from "@secondbrain/ui";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { Screen } from "@/features/shell";

import { ActivityLine } from "./ActivityLine";
import {
  ACTIVITY_KINDS,
  ACTIVITY_LAST_DAYS,
  type ActivitySelection,
  NO_ACTIVITY_SELECTION,
  TEAMS_KEY,
  teamActivityFilter,
  toggledIn,
} from "./teamModel";

const PAGE_SIZE = 50;

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <View className="gap-1">
      <Text variant="caption" tone="muted">
        {label}
      </Text>
      <View className="flex-row flex-wrap gap-2">{children}</View>
    </View>
  );
}

/**
 * A team's activity log (PRD A1, A2, TK6; T5.2.3), narrowed by person, kind and date. The server
 * returns only the events of items the user can see; the filters only narrow that.
 */
export function TeamActivityScreen({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const [selection, setSelection] = useState<ActivitySelection>(NO_ACTIVITY_SELECTION);
  const detail = useQuery({
    queryKey: [...TEAMS_KEY, id, "detail"],
    queryFn: () => api.teams.get(id),
  });
  const log = useInfiniteQuery({
    queryKey: [...TEAMS_KEY, id, "activity", "log", selection],
    // `since` is worked out when the page is fetched, so "last 7 days" means from now.
    queryFn: ({ pageParam }) =>
      api.activity.filtered(teamActivityFilter(id, selection), {
        limit: PAGE_SIZE,
        cursor: pageParam ?? undefined,
      }),
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.next_cursor,
    enabled: detail.isSuccess,
  });
  if (detail.isError) {
    // Not in the team: nothing about it is shown (V9).
    return (
      <Screen title={t("teams.activityLog.title")}>
        <EmptyState title={t("teams.activityLog.notMember")} />
      </Screen>
    );
  }
  const members = detail.data?.members ?? [];
  const names = new Map(members.map((m) => [m.user_id, m.display_name]));
  const events = log.data?.pages.flatMap((page) => page.items) ?? [];
  const team = detail.data?.team;
  return (
    <Screen
      title={
        team === undefined
          ? t("teams.activityLog.title")
          : t("teams.activityLog.titleOf", { name: team.name })
      }
    >
      <Card className="gap-3">
        <Row label={t("teams.activityLog.person")}>
          {members.map((member) => (
            <TagChip
              key={member.user_id}
              label={member.display_name}
              selected={selection.people.includes(member.user_id)}
              onPress={() => {
                const all = members.map((m) => m.user_id);
                setSelection({
                  ...selection,
                  people: toggledIn(all, selection.people, member.user_id),
                });
              }}
            />
          ))}
        </Row>
        <Row label={t("teams.activityLog.kind")}>
          {ACTIVITY_KINDS.map((kind) => (
            <TagChip
              key={kind}
              label={t(`teams.activityLog.kinds.${kind}`)}
              selected={selection.kinds.includes(kind)}
              onPress={() => {
                setSelection({
                  ...selection,
                  kinds: toggledIn(ACTIVITY_KINDS, selection.kinds, kind),
                });
              }}
            />
          ))}
        </Row>
        <Row label={t("teams.activityLog.date")}>
          {ACTIVITY_LAST_DAYS.map((days) => (
            <TagChip
              key={days}
              label={t("views.lastDays", { count: days })}
              selected={selection.lastDays === days}
              onPress={() => {
                setSelection({
                  ...selection,
                  lastDays: selection.lastDays === days ? null : days,
                });
              }}
            />
          ))}
        </Row>
      </Card>
      {log.isError ? (
        <EmptyState
          title={t("teams.activityLog.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void log.refetch();
            },
          }}
        />
      ) : log.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : events.length === 0 ? (
        <EmptyState title={t("teams.activityLog.empty")} />
      ) : (
        <Card className="gap-2">
          {events.map((event) => (
            <ActivityLine key={event.id} event={event} names={names} />
          ))}
          {log.hasNextPage ? (
            <View className="self-start pt-2">
              <Button
                title={t("teams.activityLog.more")}
                variant="secondary"
                size="sm"
                disabled={log.isFetchingNextPage}
                onPress={() => {
                  void log.fetchNextPage();
                }}
              />
            </View>
          ) : null}
        </Card>
      )}
    </Screen>
  );
}
