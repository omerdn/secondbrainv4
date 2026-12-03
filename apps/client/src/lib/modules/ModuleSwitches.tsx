import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { ModuleState } from "@secondbrain/api-types";
import { Card, TagChip, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { registeredModules } from "./registry";
import { MODULES_KEY, withStates } from "./useModules";

/**
 * Turning add-on modules on and off (M1): one's own in settings, a team's in team settings
 * (admins switch, others read). Hidden while no module is registered.
 */
export function ModuleSwitches({
  teamId,
  canSwitch = true,
}: {
  teamId?: string;
  canSwitch?: boolean;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const key = teamId === undefined ? MODULES_KEY : [...MODULES_KEY, "team", teamId];
  const states = useQuery({
    queryKey: key,
    queryFn: () => (teamId === undefined ? api.modules.list() : api.modules.team(teamId)),
    enabled: registeredModules().length > 0,
  });
  const set = useIdempotentMutation<ModuleState, { key: string; enabled: boolean }>(
    (change, idempotencyKey) =>
      teamId === undefined
        ? api.modules.set(change.key, { enabled: change.enabled }, { idempotencyKey })
        : api.modules.setTeam(teamId, change.key, { enabled: change.enabled }, { idempotencyKey }),
    {
      onSuccess: async () => {
        // A team's switch changes what its members may use too.
        await client.invalidateQueries({ queryKey: MODULES_KEY });
      },
    },
  );
  const rows = withStates(states.data);
  if (rows.length === 0) return null;
  return (
    <Card className="gap-3">
      <Text variant="heading">{t("modules.title")}</Text>
      <Text tone="muted">{teamId === undefined ? t("modules.hint") : t("modules.teamHint")}</Text>
      {rows.map(({ module, state }) => {
        const name = module.label(t);
        return (
          <View key={module.key} className="flex-row flex-wrap items-center gap-2">
            <Text className="flex-1">{name}</Text>
            {teamId === undefined && !state.enabled && state.available ? (
              <Text variant="caption" tone="muted">
                {t("modules.viaTeam")}
              </Text>
            ) : null}
            <TagChip
              label={state.enabled ? t("modules.on") : t("modules.offShort")}
              selected={state.enabled}
              accessibilityLabel={t(state.enabled ? "modules.turnOff" : "modules.turnOn", { name })}
              onPress={
                canSwitch && !set.isPending
                  ? () => {
                      set.mutate({ key: module.key, enabled: !state.enabled });
                    }
                  : undefined
              }
            />
          </View>
        );
      })}
      {set.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("modules.failed")}
        </Text>
      ) : null}
    </Card>
  );
}
