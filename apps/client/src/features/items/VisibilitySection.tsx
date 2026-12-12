import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item, TeamVisibilityMode } from "@secondbrain/api-types";
import { TagChip, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { ShareConfirmDialog } from "@/lib/share";
import { VISIBILITY_MODES, widens } from "@/lib/teams";

/**
 * Who in the team may see a team item (PRD V12, T5.2.5). Whoever may manage the item changes the
 * mode; a wider mode is shown with the people who would gain access and needs approval first
 * (V7). Narrowing applies at once.
 */
export function VisibilitySection({ item, canManage }: { item: Item; canManage: boolean }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [pending, setPending] = useState<TeamVisibilityMode | null>(null);
  const current = item.team_visibility ?? "all";
  const change = useIdempotentMutation<Item, TeamVisibilityMode>(
    (visibility, idempotencyKey) =>
      api.items.setVisibility(item.id, { visibility }, { idempotencyKey }),
    {
      onSuccess: async (updated) => {
        setPending(null);
        client.setQueryData(["item", item.id], updated);
        await Promise.all([
          client.invalidateQueries({ queryKey: ["item", item.id] }),
          client.invalidateQueries({ queryKey: ["tasks"] }),
        ]);
      },
    },
  );
  if (item.owner.type !== "team") return null;
  const editable = canManage && item.deleted_at === null;
  return (
    <View className="gap-2">
      <Text variant="small" weight={600} tone="muted">
        {t("placement.visibility")}
      </Text>
      <View className="flex-row flex-wrap gap-2">
        {VISIBILITY_MODES.map((mode) => (
          <TagChip
            key={mode}
            label={t(`teams.visibility.${mode}`)}
            selected={current === mode}
            onPress={
              editable && mode !== current
                ? () => {
                    if (widens(current, mode)) {
                      setPending(mode);
                    } else {
                      change.mutate(mode);
                    }
                  }
                : undefined
            }
          />
        ))}
      </View>
      {change.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("placement.changeFailed")}
        </Text>
      ) : null}
      <ShareConfirmDialog
        request={
          pending === null
            ? null
            : { action: "set_visibility", item_id: item.id, visibility: pending }
        }
        confirmLabel={t("placement.widen")}
        busy={change.isPending}
        onConfirm={() => {
          if (pending !== null) change.mutate(pending);
        }}
        onCancel={() => {
          setPending(null);
        }}
      />
    </View>
  );
}
