import { useApi } from "@secondbrain/api-client/react";
import { Button, TagChip, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ScrollView, View } from "react-native";

import { personalColor, useTagColors } from "@/lib/tags";

import { useTagFilter } from "./TagFilterProvider";

/**
 * The strip of tags at the top of the app, centered and scrolling sideways (PRD E5). Choosing
 * tags narrows every main screen to items carrying any of them (E6). Hidden when the user has
 * no tags yet.
 */
export function TagStrip() {
  const { t } = useTranslation();
  const api = useApi();
  const filter = useTagFilter();
  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list });
  const colorOf = useTagColors(tags.data);
  if (tags.data === undefined || tags.data.length === 0) return null;
  const active = filter.selected.length > 0;
  return (
    <View testID="tag-strip" className="gap-1 py-2" accessibilityLabel={t("tagFilter.label")}>
      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        contentContainerStyle={{ flexGrow: 1, justifyContent: "center", alignItems: "center" }}
        contentContainerClassName="gap-2 px-4"
      >
        {tags.data.map((tag) => (
          <TagChip
            key={tag.id}
            label={tag.name}
            teamColor={colorOf(tag)}
            color={personalColor(tag)}
            selected={filter.selected.includes(tag.id)}
            accessibilityLabel={t("tagFilter.chip", { name: tag.name })}
            onPress={() => {
              filter.toggle(tag.id);
            }}
          />
        ))}
        {active ? (
          <Button title={t("tagFilter.clear")} size="sm" variant="ghost" onPress={filter.clear} />
        ) : null}
      </ScrollView>
      {filter.failed ? (
        <Text variant="caption" tone="danger" className="text-center">
          {t("tagFilter.failed")}
        </Text>
      ) : filter.truncated ? (
        <Text variant="caption" tone="muted" className="text-center">
          {t("tagFilter.truncated")}
        </Text>
      ) : null}
    </View>
  );
}
