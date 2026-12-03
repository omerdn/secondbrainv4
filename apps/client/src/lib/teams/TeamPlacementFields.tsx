import { useApi } from "@secondbrain/api-client/react";
import { TagChip, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { inTeam, type Placement, toggledPerson, VISIBILITY_MODES } from "./placement";
import { TEAMS_LIST_KEY } from "./TeamBadge";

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
 * Chooses who owns a new task, routine, goal or tracker (PRD V12, TK4, T5.2.5): the user or one
 * of their teams. For a team: who may see it, and its assignees and watchers among the team's
 * active members other than the user (the creator is never added, N3).
 */
export function TeamPlacementFields({
  value,
  me,
  onChange,
}: {
  value: Placement;
  /** The signed-in user, left out of the people to choose. */
  me: string | null;
  onChange: (placement: Placement) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const teams = useQuery({ queryKey: TEAMS_LIST_KEY, queryFn: api.teams.list });
  const teamId = value?.team_id ?? null;
  const detail = useQuery({
    queryKey: ["teams", teamId, "detail"],
    queryFn: () => api.teams.get(teamId ?? ""),
    enabled: teamId !== null,
  });
  // No team, no choice to make.
  if ((teams.data ?? []).length === 0) return null;
  const people = (detail.data?.members ?? []).filter(
    (member) => member.active && member.user_id !== me,
  );
  return (
    <View className="gap-3">
      <Row label={t("placement.owner")}>
        <TagChip
          label={t("placement.personal")}
          selected={value === null}
          onPress={() => {
            onChange(null);
          }}
        />
        {(teams.data ?? []).map((team) => (
          <TagChip
            key={team.id}
            label={team.name}
            teamColor={team.color}
            selected={teamId === team.id}
            onPress={() => {
              onChange(inTeam(team.id, value));
            }}
          />
        ))}
      </Row>
      {value !== null ? (
        <>
          <Row label={t("placement.visibility")}>
            {VISIBILITY_MODES.map((mode) => (
              <TagChip
                key={mode}
                label={t(`teams.visibility.${mode}`)}
                selected={(value.visibility ?? "all") === mode}
                onPress={() => {
                  onChange({ ...value, visibility: mode });
                }}
              />
            ))}
          </Row>
          {people.length > 0 ? (
            <>
              <Row label={t("placement.assignees")}>
                {people.map((member) => (
                  <TagChip
                    key={member.user_id}
                    label={member.display_name}
                    accessibilityLabel={t("placement.assigneeOf", { name: member.display_name })}
                    selected={value.assignees?.includes(member.user_id) ?? false}
                    onPress={() => {
                      onChange(toggledPerson(value, "assignees", member.user_id));
                    }}
                  />
                ))}
              </Row>
              <Row label={t("placement.watchers")}>
                {people.map((member) => (
                  <TagChip
                    key={member.user_id}
                    label={member.display_name}
                    accessibilityLabel={t("placement.watcherOf", { name: member.display_name })}
                    selected={value.watchers?.includes(member.user_id) ?? false}
                    onPress={() => {
                      onChange(toggledPerson(value, "watchers", member.user_id));
                    }}
                  />
                ))}
              </Row>
            </>
          ) : null}
        </>
      ) : null}
    </View>
  );
}
