import { useApi } from "@secondbrain/api-client/react";
import type { Template } from "@secondbrain/api-types";
import { EmptyState, Icon, Input, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { Screen } from "@/features/shell";
import { useOpenItem } from "@/lib/detail";

import { bySource } from "./model";
import { TemplateCard } from "./TemplateCard";
import { UseTemplateSheet } from "./UseTemplateSheet";

/**
 * The template gallery (T7.3.3): goal templates (ŞB1), system ones, one's own and friends'
 * shared ones, with search. Only templates the caller may see come from the server (V9).
 */
export function TemplatesScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const openItem = useOpenItem();
  const [q, setQ] = useState("");
  const [using, setUsing] = useState<Template | null>(null);
  const query = q.trim();
  const templates = useQuery({
    queryKey: ["templates", query],
    queryFn: () => api.templates.list({ q: query }),
  });
  return (
    <Screen title={t("nav.templates")}>
      <View className="gap-4">
        <Text tone="muted">{t("templates.intro")}</Text>
        <Input label={t("templates.search")} value={q} onChangeText={setQ} />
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
          <EmptyState
            framed
            icon={<Icon icon="templates" />}
            title={t("templates.emptyTitle")}
            description={t("templates.emptyHint")}
          />
        ) : (
          bySource(templates.data).map((group) => (
            <View key={group.source} className="gap-3">
              <Text variant="eyebrow" tone="subtle" accessibilityRole="header">
                {t(`templates.sources.${group.source}`)}
              </Text>
              <View className="flex-row flex-wrap gap-3">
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
          openItem(used.kind, used.item_id);
        }}
      />
    </Screen>
  );
}
