import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { CreateTemplateRequest, Item, Template } from "@secondbrain/api-types";
import { Button, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { canBeTemplate } from "./model";

/**
 * "Save as template" on an item the caller may edit (T7.3.3): keeps only its structure, private
 * until shared from the gallery. Renders nothing for kinds that cannot become a template.
 */
export function SaveAsTemplate({ item, canEdit }: { item: Item; canEdit: boolean }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const save = useIdempotentMutation<Template, CreateTemplateRequest>(
    (body, idempotencyKey) => api.templates.create(body, { idempotencyKey }),
    {
      onSuccess: () => client.invalidateQueries({ queryKey: ["templates"] }),
    },
  );
  if (!canEdit || item.deleted_at !== null || !canBeTemplate(item.kind)) return null;
  return (
    <View className="gap-2">
      <View className="flex-row flex-wrap items-center gap-2">
        <Button
          title={t("templates.saveAs")}
          variant="secondary"
          size="sm"
          loading={save.isPending}
          disabled={save.isPending || save.isSuccess}
          onPress={() => {
            save.mutate({ item_id: item.id });
          }}
        />
        {save.isSuccess ? (
          <Button
            title={t("templates.openGallery")}
            variant="ghost"
            size="sm"
            onPress={() => {
              const href = "/templates" as Href;
              router.push(href);
            }}
          />
        ) : null}
      </View>
      <Text tone={save.isError ? "danger" : "muted"}>
        {save.isError
          ? t("templates.saveFailed")
          : save.isSuccess
            ? t("templates.saved")
            : t("templates.saveAsHint")}
      </Text>
    </View>
  );
}
