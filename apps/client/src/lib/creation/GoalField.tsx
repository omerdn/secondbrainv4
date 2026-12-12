import { useApi } from "@secondbrain/api-client/react";
import { Select, Text } from "@secondbrain/ui";
import { useQueries, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { creationGoals, goalFilter, type GoalRef } from "./model";

/**
 * The goal a new task or routine counts towards (PRD D12, optional). Only goals the caller may
 * link to are offered (D8): their own, and those of others where they may edit. Completed,
 * archived and deleted goals are left out.
 */
export function GoalField({
  me,
  teamId,
  value,
  onChange,
}: {
  me: string | null;
  /** The new item's team: a team's item goes to the team's goals, a personal one to personal. */
  teamId: string | null;
  value: GoalRef | null;
  onChange: (goal: GoalRef | null) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const goals = useQuery({
    queryKey: ["items", "filter", "creation-goals", teamId],
    queryFn: () => api.items.filter(goalFilter(teamId), { limit: 200 }),
  });
  const { own, others } = creationGoals(goals.data?.items ?? [], me, teamId);
  const access = useQueries({
    queries: others.map((goal) => ({
      queryKey: ["item", goal.id, "access"],
      queryFn: () => api.access.explanation(goal.id),
    })),
  });
  const offered = [
    ...own,
    ...others.filter((_, at) => access[at]?.data?.permissions.includes("edit") ?? false),
  ];
  const waiting = goals.isPending || access.some((query) => query.isPending);
  const label = t("creation.goal.label");
  if (goals.isError || (!waiting && offered.length === 0)) {
    return (
      <>
        <Text variant="small" weight={600}>
          {label}
        </Text>
        <Text tone={goals.isError ? "danger" : "muted"}>
          {t(goals.isError ? "creation.goal.failed" : "creation.goal.none")}
        </Text>
      </>
    );
  }
  return (
    <Select
      label={label}
      placeholder={t("creation.goal.pick")}
      disabled={waiting}
      options={[
        ...(value === null ? [] : [{ value: "", label: t("creation.goal.clear") }]),
        ...offered.map((goal) => ({ value: goal.id, label: goal.title })),
      ]}
      value={value?.id ?? null}
      onChange={(id) => {
        const goal = offered.find((g) => g.id === id);
        onChange(goal === undefined ? null : { id: goal.id, title: goal.title });
      }}
    />
  );
}
