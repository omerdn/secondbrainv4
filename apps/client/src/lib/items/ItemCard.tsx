import type { Item, Tag } from "@secondbrain/api-types";
import { Card, TagChip, Text, themes, useScheme } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { KindTile, kindLook } from "./KindTile";
import { kindLabel } from "./labels";
import { personalColor, useTagColors } from "../tags/colors";
import { ModuleCardBody } from "../modules";
import { TeamBadge } from "../teams";
import { useStatusLine } from "./statusLines";
import { StatusLineText } from "./StatusLineText";

export interface ItemCardProps {
  item: Item;
  /** The viewer's own tags on this item. */
  tags?: readonly Tag[];
  /** Opens the item; without it the card is not pressable. */
  onPress?: () => void;
}

/** The card every item kind is listed with: kind, state, title, latest status line (S3),
 * description and tags. */
export function ItemCard({ item, tags = [], onPress }: ItemCardProps) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const line = useStatusLine(item.id);
  const colorOf = useTagColors(tags);
  const kind = t(`items.kinds.${kindLabel(item.kind)}`);
  const state =
    item.deleted_at !== null
      ? t("items.state.trash")
      : item.archived_at !== null
        ? t("items.state.archived")
        : null;
  return (
    <Card
      onPress={onPress}
      accessibilityLabel={`${kind}: ${item.title}`}
      style={{ paddingVertical: 14, paddingHorizontal: 16 }}
    >
      <View className="flex-row items-start" style={{ gap: 14 }}>
        <KindTile kind={item.kind} />
        <View className="flex-1" style={{ gap: 4 }}>
          <View className="flex-row flex-wrap items-center gap-2">
            <Text
              variant="eyebrow"
              tone="inherit"
              style={{ color: c[kindLook(item.kind).fg], letterSpacing: 0.48 }}
            >
              {kind}
            </Text>
            <TeamBadge item={item} />
            {state !== null ? (
              <Text variant="meta" weight={400} tone="muted" style={{ marginLeft: "auto" }}>
                {state}
              </Text>
            ) : null}
          </View>
          <Text variant="item" numberOfLines={2}>
            {item.title}
          </Text>
          <ModuleCardBody item={item} />
          {line !== null ? <StatusLineText line={line} /> : null}
          {item.description !== null ? (
            <Text variant="small" tone="muted" numberOfLines={2}>
              {item.description}
            </Text>
          ) : null}
          {tags.length > 0 ? (
            <View className="flex-row flex-wrap gap-1" style={{ paddingTop: 4 }}>
              {tags.map((tag) => (
                <TagChip
                  key={tag.id}
                  label={tag.name}
                  teamColor={colorOf(tag)}
                  color={personalColor(tag)}
                />
              ))}
            </View>
          ) : null}
        </View>
      </View>
    </Card>
  );
}
