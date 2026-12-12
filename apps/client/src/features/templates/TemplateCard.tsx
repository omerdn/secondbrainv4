import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Template, TemplateBody } from "@secondbrain/api-types";
import { Button, Card, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { KindTile } from "@/lib/items";

import { ShareTemplateSheet } from "./ShareTemplateSheet";

/** The template's structure in one line. */
function summary(t: TFunction, body: TemplateBody): string {
  switch (body.kind) {
    case "task":
      return body.duration_days === undefined
        ? t("templates.summary.task", { n: body.subtasks.length })
        : t("templates.summary.taskDays", { n: body.subtasks.length, days: body.duration_days });
    case "routine":
      return t("templates.summary.routine", { n: body.daily_target });
    case "goal": {
      // ŞB2: the goal's length, then what it brings, the empty kinds left out.
      const parts = [
        t("templates.summary.goal", { days: body.duration_days + 1 }),
        ...(
          [
            ["tasks", body.tasks.length],
            ["routines", body.routines.length],
            ["trackers", body.trackers.length],
            ["pages", body.pages.length],
          ] as const
        ).flatMap(([key, count]) =>
          count > 0 ? [t(`templates.summary.parts.${key}`, { count })] : [],
        ),
      ];
      return parts.join(" · ");
    }
    case "notebook":
      return t("templates.summary.notebook", { n: body.pages.length });
    case "tracker": {
      const values = { target: body.target_value, unit: body.unit };
      switch (body.period.type) {
        case "day":
          return t("templates.summary.tracker.day", values);
        case "week":
          return t("templates.summary.tracker.week", values);
        case "month":
          return t("templates.summary.tracker.month", values);
        case "total":
          return t("templates.summary.tracker.total", values);
        case "range":
          return t("templates.summary.tracker.range", { ...values, days: body.period.days + 1 });
      }
    }
  }
}

/** One gallery entry: what it makes, its structure, and what the caller may do with it. */
export function TemplateCard({ template, onUse }: { template: Template; onUse: () => void }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const refresh = () => client.invalidateQueries({ queryKey: ["templates"] });
  const [sharing, setSharing] = useState(false);
  const remove = useIdempotentMutation<unknown, undefined>(
    (_, idempotencyKey) => api.templates.remove(template.id, { idempotencyKey }),
    { onSuccess: refresh },
  );
  const mine = template.source === "mine";
  const audience =
    template.visibility === "friends"
      ? t("templates.sharedWithFriends")
      : template.visibility === "selected"
        ? t("templates.sharedWithSome", { count: template.shared_with.length })
        : t("templates.private");
  const label = [
    template.author !== null ? t("templates.by", { name: template.author }) : null,
    mine ? audience : null,
  ]
    .filter((part) => part !== null)
    .join(" · ");
  return (
    <Card
      style={{
        flexGrow: 1,
        flexShrink: 1,
        flexBasis: 320,
        maxWidth: 594,
        minWidth: 0,
        padding: 20,
      }}
    >
      <View className="flex-1 gap-3">
        <View className="flex-row items-start" style={{ gap: 14 }}>
          <KindTile kind={template.body.kind} size={44} />
          <View className="flex-1">
            <Text weight={700} accessibilityRole="header" style={{ fontSize: 17, lineHeight: 23 }}>
              {template.title}
            </Text>
            <Text variant="meta" weight={400} tone="muted">
              {summary(t, template.body)}
            </Text>
            {label.length > 0 ? (
              <Text variant="meta" weight={400} tone="muted">
                {label}
              </Text>
            ) : null}
          </View>
        </View>
        {template.description !== null ? (
          <Text variant="small" tone="strong">
            {template.description}
          </Text>
        ) : null}
        {/* The buttons of a row of cards line up at the bottom. */}
        <View className="flex-row flex-wrap gap-2" style={{ marginTop: "auto" }}>
          <Button
            title={t("templates.use")}
            size="sm"
            variant="soft"
            accessibilityLabel={t("templates.useOf", { title: template.title })}
            onPress={onUse}
          />
          {mine ? (
            <Button
              title={t("templates.share.open")}
              size="sm"
              variant="secondary"
              accessibilityLabel={t("templates.share.openOf", { title: template.title })}
              onPress={() => {
                setSharing(true);
              }}
            />
          ) : null}
          {mine ? (
            <Button
              title={t(confirming ? "templates.confirmDelete" : "templates.delete")}
              size="sm"
              variant={confirming ? "danger" : "ghost"}
              loading={remove.isPending}
              onPress={() => {
                if (confirming) remove.mutate(undefined);
                else setConfirming(true);
              }}
            />
          ) : null}
        </View>
        {remove.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("templates.saveFailed")}
          </Text>
        ) : null}
      </View>
      {sharing ? (
        <ShareTemplateSheet
          template={template}
          onClose={() => {
            setSharing(false);
          }}
          onSaved={() => {
            setSharing(false);
            void refresh();
          }}
        />
      ) : null}
    </Card>
  );
}
