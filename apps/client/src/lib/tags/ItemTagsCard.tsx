import type { Tag } from "@secondbrain/api-types";
import { useApi } from "@secondbrain/api-client/react";
import { Button, Card, TagChip, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { personalColor, useTagColors } from "./colors";
import { TagPicker } from "./TagPicker";

/**
 * The tags on an item, as the caller sees them (PRD E2, E3), and a button to change them
 * (E8). `initial` seeds the list when the detail response already carries it.
 */
export function ItemTagsCard({
  itemId,
  readOnly = false,
  initial,
}: {
  itemId: string;
  readOnly?: boolean;
  initial?: Tag[];
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [picking, setPicking] = useState(false);
  const tags = useQuery({
    queryKey: ["item", itemId, "tags"],
    queryFn: () => api.items.tags(itemId),
    initialData: initial,
  });
  const colorOf = useTagColors(tags.data);
  return (
    <Card className="gap-3">
      <Text variant="small" weight={600}>
        {t("nav.tags")}
      </Text>
      {tags.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : tags.isError ? (
        <Text tone="danger">{t("tags.loadFailed")}</Text>
      ) : tags.data.length === 0 ? (
        <Text tone="muted">{t("tags.noneOnItem")}</Text>
      ) : (
        <View className="flex-row flex-wrap gap-2">
          {tags.data.map((tag) => (
            <TagChip
              key={tag.id}
              label={tag.name}
              teamColor={colorOf(tag)}
              color={personalColor(tag)}
            />
          ))}
        </View>
      )}
      {readOnly ? null : (
        <View className="self-start">
          <Button
            title={t("tags.edit")}
            variant="secondary"
            size="sm"
            onPress={() => {
              setPicking(true);
            }}
          />
        </View>
      )}
      <TagPicker
        itemId={itemId}
        visible={picking}
        onClose={() => {
          setPicking(false);
        }}
      />
    </Card>
  );
}
