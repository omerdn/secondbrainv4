import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Template, UseTemplateRequest, UsedTemplate } from "@secondbrain/api-types";
import { Button, Input, Sheet, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { deviceTimeZone, todayIn } from "@/lib/dates";

import { isDay } from "./model";

/** Makes a new object from a template: its title and the day it starts (T7.3.3). */
export function UseTemplateSheet({
  template,
  onClose,
  onUsed,
}: {
  template: Template | null;
  onClose: () => void;
  onUsed: (used: UsedTemplate) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const timezone = deviceTimeZone();
  const [title, setTitle] = useState("");
  const [start, setStart] = useState("");
  const [error, setError] = useState<"title" | "start" | null>(null);
  useEffect(() => {
    if (template !== null) {
      setTitle(template.title);
      setStart(todayIn(timezone));
      setError(null);
    }
  }, [template, timezone]);
  const use = useIdempotentMutation<UsedTemplate, UseTemplateRequest>(
    (body, idempotencyKey) => {
      if (template === null) throw new Error("no template");
      return api.templates.use(template.id, body, { idempotencyKey });
    },
    {
      onSuccess: async (used) => {
        await client.invalidateQueries();
        onUsed(used);
      },
    },
  );
  const submit = () => {
    if (title.trim() === "") {
      setError("title");
      return;
    }
    if (!isDay(start)) {
      setError("start");
      return;
    }
    setError(null);
    use.mutate({ title: title.trim(), timezone, start_date: start });
  };
  const datedKind = template !== null && template.kind !== "notebook";
  return (
    <Sheet
      visible={template !== null}
      onClose={onClose}
      title={t("templates.useTitle")}
      closeLabel={t("tags.close")}
      footer={
        <Button
          title={t("templates.create")}
          loading={use.isPending}
          disabled={use.isPending}
          onPress={submit}
        />
      }
    >
      <View className="gap-3">
        <Input
          label={t("templates.fields.title")}
          value={title}
          error={error === "title" ? t("templates.errors.title") : undefined}
          onChangeText={setTitle}
        />
        {datedKind ? (
          <Input
            label={t("templates.fields.start")}
            placeholder="2026-12-01"
            value={start}
            error={error === "start" ? t("templates.errors.start") : undefined}
            onChangeText={setStart}
          />
        ) : null}
        {use.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("templates.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
