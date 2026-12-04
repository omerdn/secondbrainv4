import { useApi } from "@secondbrain/api-client/react";
import type { SearchHit } from "@secondbrain/api-types";
import { Input, Sheet, TagChip, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { useOpenItem } from "@/lib/detail";
import { kindLabel } from "@/lib/items";
import { suggestTags, useTagFilter } from "@/lib/tag-filter";
import { personalColor, useTagColors } from "@/lib/tags";

/** How long typing pauses before a search goes out. */
export const SEARCH_DEBOUNCE_MS = 250;

/**
 * Global search (PRD AR1): titles, descriptions, the caller's tags and page contents. It also
 * sets the app-wide tag filter (E6, T7.6.10): matching tags are offered above the results (`#`
 * first: tags only), and the chosen tags show as chips that can be removed. Choosing a tag changes
 * the filter, not the search.
 */
export function SearchSheet({ visible, onClose }: { visible: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const api = useApi();
  const openItem = useOpenItem();
  const [text, setText] = useState("");
  const [query, setQuery] = useState("");
  const filter = useTagFilter();
  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list, enabled: visible });
  const colorOf = useTagColors(tags.data);
  const suggestions = suggestTags(tags.data ?? [], text, filter.selected);
  const chosen = (tags.data ?? []).filter((tag) => filter.selected.includes(tag.id));
  useEffect(() => {
    const id = setTimeout(() => {
      const trimmed = text.trim();
      // `#…` looks for tags only; no item search goes out.
      setQuery(trimmed.startsWith("#") ? "" : trimmed);
    }, SEARCH_DEBOUNCE_MS);
    return () => {
      clearTimeout(id);
    };
  }, [text]);
  const results = useQuery({
    queryKey: ["search", query],
    enabled: visible && query !== "",
    queryFn: () => api.search.query(query),
  });
  const close = () => {
    setText("");
    setQuery("");
    onClose();
  };
  const open = (hit: SearchHit) => {
    close();
    openItem(hit.item.kind, hit.item.id);
  };
  return (
    <Sheet visible={visible} onClose={close} title={t("search.title")} closeLabel={t("tags.close")}>
      <View className="gap-3">
        <Input
          label={t("search.label")}
          value={text}
          onChangeText={setText}
          autoFocus
          autoCapitalize="none"
          autoCorrect={false}
          maxLength={100}
          returnKeyType="search"
          onSubmitEditing={() => {
            const first = results.data?.[0];
            if (first !== undefined) open(first);
          }}
        />
        {chosen.length > 0 ? (
          <View className="gap-1">
            <Text variant="label" tone="muted">
              {t("search.chosenTags")}
            </Text>
            <View className="flex-row flex-wrap gap-2">
              {chosen.map((tag) => (
                <TagChip
                  key={tag.id}
                  label={tag.name}
                  teamColor={colorOf(tag)}
                  color={personalColor(tag)}
                  selected
                  accessibilityLabel={t("search.removeTag", { name: tag.name })}
                  onPress={() => {
                    filter.toggle(tag.id);
                  }}
                />
              ))}
            </View>
          </View>
        ) : null}
        {suggestions.matches.length > 0 ? (
          <View className="gap-1">
            <Text variant="label" tone="muted">
              {t("search.tags")}
            </Text>
            <View className="flex-row flex-wrap gap-2">
              {suggestions.matches.map((tag) => (
                <TagChip
                  key={tag.id}
                  label={tag.name}
                  teamColor={colorOf(tag)}
                  color={personalColor(tag)}
                  selected={false}
                  accessibilityLabel={t("search.addTag", { name: tag.name })}
                  onPress={() => {
                    filter.toggle(tag.id);
                  }}
                />
              ))}
            </View>
          </View>
        ) : suggestions.tagsOnly ? (
          <Text tone="muted">{t("search.noTags")}</Text>
        ) : null}
        {suggestions.tagsOnly ? null : query === "" ? (
          <Text tone="muted">{t("search.hint")}</Text>
        ) : results.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : results.isError ? (
          <Text tone="danger">{t("search.failed")}</Text>
        ) : results.data.length === 0 ? (
          <Text tone="muted">{t("search.none", { query })}</Text>
        ) : (
          results.data.map((hit) => <ResultRow key={hit.item.id} hit={hit} onPress={open} />)
        )}
      </View>
    </Sheet>
  );
}

function ResultRow({ hit, onPress }: { hit: SearchHit; onPress: (hit: SearchHit) => void }) {
  const { t } = useTranslation();
  const kind = t(`items.kinds.${kindLabel(hit.item.kind)}`);
  const where =
    hit.field === "tag" && hit.snippet !== null
      ? t("search.byTag", { tag: hit.snippet })
      : t(`search.fields.${hit.field}`);
  return (
    <Pressable
      accessibilityRole="link"
      accessibilityLabel={`${kind}: ${hit.item.title}`}
      onPress={() => {
        onPress(hit);
      }}
      className="gap-0.5 rounded-md border border-border p-3"
    >
      <Text variant="caption" tone="muted">
        {`${kind} · ${where}`}
        {hit.item.archived_at !== null ? ` · ${t("items.state.archived")}` : ""}
      </Text>
      <Text numberOfLines={2}>{hit.item.title}</Text>
      {hit.field === "content" && hit.snippet !== null ? (
        <Text variant="caption" tone="muted" numberOfLines={2}>
          {hit.snippet}
        </Text>
      ) : null}
    </Pressable>
  );
}
