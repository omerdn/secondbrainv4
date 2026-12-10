import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Template, TemplateVisibility, UpdateTemplateRequest } from "@secondbrain/api-types";
import { Button, Sheet, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { FriendChecklist } from "@/lib/people";

/** What the owner picks from; the public catalog is not open to people yet. */
const CHOICES = ["private", "friends", "selected"] as const;
type Choice = (typeof CHOICES)[number];

const choiceOf = (visibility: TemplateVisibility): Choice =>
  visibility === "friends" || visibility === "selected" ? visibility : "private";

/**
 * Who sees one's template (ŞB3, V1): only oneself, all friends, or chosen friends picked from
 * the friend list (UX13). Saved at once with Save.
 */
export function ShareTemplateSheet({
  template,
  onClose,
  onSaved,
}: {
  template: Template;
  onClose: () => void;
  onSaved: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [choice, setChoice] = useState<Choice>(choiceOf(template.visibility));
  const [chosen, setChosen] = useState<string[]>(template.shared_with);
  const [missing, setMissing] = useState(false);
  const friends = useQuery({
    queryKey: ["friends", "list"],
    queryFn: () => api.friends.list(),
    enabled: choice === "selected",
  });
  const save = useIdempotentMutation<Template, UpdateTemplateRequest>(
    (body, idempotencyKey) => api.templates.update(template.id, body, { idempotencyKey }),
    { onSuccess: onSaved },
  );
  const submit = () => {
    if (choice === "selected" && chosen.length === 0) {
      setMissing(true);
      return;
    }
    setMissing(false);
    save.mutate(
      choice === "selected" ? { visibility: choice, shared_with: chosen } : { visibility: choice },
    );
  };
  return (
    <Sheet
      visible
      onClose={onClose}
      title={t("templates.share.title")}
      closeLabel={t("tags.close")}
      footer={
        <Button
          title={t("templates.share.save")}
          loading={save.isPending}
          disabled={save.isPending}
          onPress={submit}
        />
      }
    >
      <View className="gap-3">
        <View className="gap-2" accessibilityRole="radiogroup">
          {CHOICES.map((each) => (
            <Pressable
              key={each}
              accessibilityRole="radio"
              accessibilityState={{ selected: choice === each }}
              accessibilityLabel={t(`templates.share.${each}`)}
              onPress={() => {
                setChoice(each);
              }}
              className={`rounded-md border px-3 py-2 ${
                choice === each ? "border-primary bg-primary/10" : "border-border"
              }`}
            >
              <Text>{t(`templates.share.${each}`)}</Text>
            </Pressable>
          ))}
        </View>
        {choice === "selected" ? (
          friends.isPending ? (
            <Text tone="muted">{t("common.loading")}</Text>
          ) : friends.isError ? (
            <Text tone="danger">{t("templates.loadFailed")}</Text>
          ) : friends.data.length === 0 ? (
            <Text tone="muted">{t("templates.share.noFriends")}</Text>
          ) : (
            <FriendChecklist friends={friends.data} selected={chosen} onChange={setChosen} />
          )
        ) : null}
        {missing ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("templates.share.pickOne")}
          </Text>
        ) : null}
        {save.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("templates.saveFailed")}
          </Text>
        ) : null}
      </View>
    </Sheet>
  );
}
