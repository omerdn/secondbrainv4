import { useApi } from "@secondbrain/api-client/react";
import type { Template, TemplateKind } from "@secondbrain/api-types";
import { EmptyState, Input, TagChip, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { Screen } from "@/features/shell";
import { itemPath } from "@/lib/items";

import { bySource, templateKinds } from "./model";
import { TemplateCard } from "./TemplateCard";
import { UseTemplateSheet } from "./UseTemplateSheet";

/**
 * The template gallery (T7.3.3): system templates, one's own and friends' shared ones, with
 * search and a kind filter. Only templates the caller may see come from the server (V9).
 */
export function TemplatesScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const [kind, setKind] = useState<TemplateKind | null>(null);
  const [q, setQ] = useState("");
  const [using, setUsing] = useState<Template | null>(null);
  const query = q.trim();
  const templates = useQuery({
    queryKey: ["templates", kind, query],
    queryFn: () => api.templates.list({ kind: kind ?? undefined, q: query }),
  });
  return (
    <Screen title={t("nav.templates")}>
      <View className="gap-4">
        <Text tone="muted">{t("templates.intro")}</Text>
        <Input label={t("templates.search")} value={q} onChangeText={setQ} />
        <View className="flex-row flex-wrap gap-2" accessibilityRole="radiogroup">
          <TagChip
            label={t("templates.allKinds")}
            selected={kind === null}
            onPress={() => {
              setKind(null);
            }}
          />
          {templateKinds.map((k) => (
            <TagChip
              key={k}
              label={t(`items.kinds.${k}`)}
              selected={kind === k}
              onPress={() => {
                setKind(k);
              }}
            />
          ))}
        </View>
        {templates.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : templates.isError ? (
          <EmptyState
            title={t("templates.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void templates.refetch();
              },
            }}
          />
        ) : templates.data.length === 0 ? (
          <EmptyState title={t("templates.emptyTitle")} description={t("templates.emptyHint")} />
        ) : (
          bySource(templates.data).map((group) => (
            <View key={group.source} className="gap-3">
              <Text variant="label" tone="muted" accessibilityRole="header">
                {t(`templates.sources.${group.source}`)}
              </Text>
              {group.templates.map((template) => (
                <TemplateCard
                  key={template.id}
                  template={template}
                  onUse={() => {
                    setUsing(template);
                  }}
                />
              ))}
            </View>
          ))
        )}
      </View>
      <UseTemplateSheet
        template={using}
        onClose={() => {
          setUsing(null);
        }}
        onUsed={(used) => {
          setUsing(null);
          const href = itemPath(used.kind, used.item_id) as Href;
          router.push(href);
        }}
      />
    </Screen>
  );
}
