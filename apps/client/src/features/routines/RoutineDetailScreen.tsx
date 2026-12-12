import { ApiError } from "@secondbrain/api-client";
import { useApi } from "@secondbrain/api-client/react";
import { Card, EmptyState, Text, SplitLayout } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import { ItemLinksCard } from "@/lib/links";
import { ItemTagsCard } from "@/lib/tags";
import { todayIn, useDateFormat } from "@/lib/dates";

import { CheckInCard } from "./CheckInCard";
import { describePlan, formatDay } from "./describe";
import { LinkedTrackersCard } from "./LinkedTrackers";
import { nextOccurrences, PREVIEW_COUNT } from "./recurrence";
import { SharedRoutineCard } from "./SharedRoutineCard";

/** A routine's plan, daily target and reminders (PRD R1-R3, R13). */
export function RoutineDetailScreen({ id }: { id: string }) {
  const { t, i18n } = useTranslation();
  const { state: session } = useSession();
  const me = session.status === "signedIn" ? session.user.id : null;
  const dateFormat = useDateFormat();
  const api = useApi();
  const routine = useQuery({
    queryKey: ["routine", id],
    queryFn: () => api.routines.get(id),
  });

  if (routine.isPending) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  if (routine.isError) {
    const notFound = routine.error instanceof ApiError && routine.error.status === 404;
    return (
      <Screen title={t("nav.routines")}>
        {notFound ? (
          <EmptyState
            title={t("items.detail.notFound")}
            description={t("items.detail.notFoundHint")}
          />
        ) : (
          <EmptyState
            title={t("routines.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void routine.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }

  const { item, timezone, daily_target, start_date, end_date, reminder_times, versions } =
    routine.data;
  const today = todayIn(timezone);
  const current =
    versions.find((v) => v.valid_from <= today && (v.valid_to === null || today <= v.valid_to)) ??
    versions.at(-1);
  const rrule = current?.rrule ?? "";
  const upcoming =
    current === undefined
      ? []
      : nextOccurrences(
          rrule,
          current.valid_from,
          today,
          PREVIEW_COUNT,
          current.valid_to ?? undefined,
        );
  return (
    <Screen title={item.title} item={item.id}>
      <SplitLayout
        main={
          <>
            <CheckInCard routine={routine.data} />
            <SharedRoutineCard routine={routine.data} />
            <Card className="gap-2">
              <Text variant="small" weight={600}>
                {t("routines.preview")}
              </Text>
              {upcoming.length === 0 ? (
                <Text tone="muted">{t("routines.noPreview")}</Text>
              ) : (
                upcoming.map((day) => (
                  <Text key={day} tone="muted">
                    {formatDay(day, i18n.language, dateFormat)}
                  </Text>
                ))
              )}
            </Card>
          </>
        }
        aside={
          <>
            <Card className="gap-2">
              <Text variant="small" weight={600}>
                {t("routines.plan")}
              </Text>
              <Text>{describePlan(rrule, t, i18n.language)}</Text>
              <Text tone="muted">{t("routines.targetPerDay", { count: daily_target })}</Text>
              <Text tone="muted">
                {end_date === null
                  ? t("routines.dates", { start: formatDay(start_date, i18n.language, dateFormat) })
                  : t("routines.datesWithEnd", {
                      start: formatDay(start_date, i18n.language, dateFormat),
                      end: formatDay(end_date, i18n.language, dateFormat),
                    })}
              </Text>
              <Text tone="muted">{t("routines.timezone", { zone: timezone })}</Text>
            </Card>
            <Card className="gap-2">
              <Text variant="small" weight={600}>
                {t("routines.reminders")}
              </Text>
              <Text tone="muted">
                {reminder_times.length === 0
                  ? t("routines.noReminders")
                  : reminder_times.join(", ")}
              </Text>
            </Card>
            <LinkedTrackersCard routine={routine.data} me={me} />
            <ItemTagsCard itemId={id} readOnly={item.deleted_at !== null} />
            <ItemLinksCard itemId={id} kind="routine" readOnly={item.deleted_at !== null} />
          </>
        }
      />
    </Screen>
  );
}
