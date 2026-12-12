import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Goal, ItemLink } from "@secondbrain/api-types";
import { Button, Card, Icon, IconButton, Input, Sheet, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { useOpenItem } from "@/lib/detail";
import { kindLabel, useItemPermissions } from "@/lib/items";

import { GOAL_LINKING_KINDS, goalCandidates, kindIcon, removableHere } from "./model";
import { GoalLinkConfirm, GoalLinkRowNote, useGoalLink } from "./useGoalLink";

function LinkRow({
  link,
  onOpen,
  onRemove,
  busy,
}: {
  link: ItemLink;
  onOpen: () => void;
  onRemove: (() => void) | undefined;
  busy: boolean;
}) {
  const { t } = useTranslation();
  const kind = t(`items.kinds.${kindLabel(link.item.kind)}`);
  return (
    <View className="flex-row items-center gap-1">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("links.openOf", { kind, title: link.item.title })}
        onPress={onOpen}
        className="flex-1 flex-row items-center gap-2 rounded-md px-1 py-1.5 active:opacity-70"
      >
        <Icon icon={kindIcon(link.item.kind)} size={18} tone="muted" />
        <Text className="flex-1" numberOfLines={2}>
          {link.item.title}
        </Text>
      </Pressable>
      {onRemove !== undefined ? (
        <IconButton
          icon="unlink"
          tone="danger"
          label={t("links.remove")}
          accessibilityLabel={t("links.removeOf", { title: link.item.title })}
          disabled={busy}
          onPress={onRemove}
        />
      ) : null}
    </View>
  );
}

/** Picks a goal for a task, routine or tracker to link to (PRD B1, D8). Rows are pressed. */
function GoalPicker({
  itemId,
  links,
  visible,
  onClose,
  check,
}: {
  itemId: string;
  links: readonly ItemLink[];
  visible: boolean;
  onClose: () => void;
  check: ReturnType<typeof useGoalLink>;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [query, setQuery] = useState("");
  const goals = useQuery({
    queryKey: ["items", "filter", "goal-link-targets"],
    queryFn: () => api.items.filter({ kinds: ["goal"] }, { limit: 200 }),
    enabled: visible,
  });
  const candidates = goals.isSuccess ? goalCandidates(goals.data.items, links, query) : [];
  return (
    <Sheet visible={visible} onClose={onClose} title={t("links.pick")} closeLabel={t("tags.close")}>
      <View className="gap-3">
        <Input label={t("links.search")} value={query} onChangeText={setQuery} />
        {goals.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : goals.isError ? (
          <IconButton
            icon="retry"
            label={t("items.detail.retry")}
            onPress={() => {
              void goals.refetch();
            }}
          />
        ) : candidates.length === 0 ? (
          <Text tone="muted">{t("links.noGoals")}</Text>
        ) : null}
        {check.failed ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("links.failed")}
          </Text>
        ) : null}
        {!goals.isSuccess || candidates.length === 0
          ? null
          : candidates.map((goal) => (
              <Pressable
                key={goal.id}
                accessibilityRole="button"
                accessibilityLabel={t("links.linkTo", { title: goal.title })}
                disabled={check.checking !== null}
                onPress={() => {
                  void check.pick(goal.id, { goalId: goal.id, itemId }).then((ok) => {
                    if (ok) onClose();
                  });
                }}
                className="gap-1 rounded-md border border-border p-3 active:opacity-70"
              >
                <View className="flex-row items-center gap-2">
                  <Icon icon="goal" size={18} tone="muted" />
                  <Text className="flex-1">{goal.title}</Text>
                </View>
                <GoalLinkRowNote
                  refusal={check.refusals[goal.id]}
                  checking={check.checking === goal.id}
                />
              </Pressable>
            ))}
      </View>
    </Sheet>
  );
}

/**
 * The objects linked to an item, under its tags (PRD UX12): kind icon and name, pressed to open.
 * Only links whose other end the viewer can see arrive from the server (V9). A task, routine or
 * tracker links to and unlinks from goals here; a goal's own links, with their shares, are
 * edited in its main column (D2, D3), and a page is linked from the page (V7).
 */
export function ItemLinksCard({
  itemId,
  kind,
  readOnly = false,
}: {
  itemId: string;
  kind: string;
  readOnly?: boolean;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const openItem = useOpenItem();
  const permissions = useItemPermissions(itemId);
  const [picking, setPicking] = useState(false);
  const links = useQuery({
    queryKey: ["item", itemId, "links"],
    queryFn: () => api.items.links(itemId),
  });
  // D8: the goal's owner and assignees link, under the goal's conditions; seeing the item is
  // enough to try (K2), and the picker says why a goal refuses it (UX2).
  const canLink =
    !readOnly && GOAL_LINKING_KINDS.includes(kind) && permissions?.includes("view") === true;
  // Removing stays with those who may link the item; a goal's managers also unlink in the goal.
  const canUnlink = canLink && permissions?.includes("link") === true;
  const settle = async (goal: Goal) => {
    client.setQueryData(["goal", goal.item.id], goal);
    await Promise.all([
      client.invalidateQueries({ queryKey: ["item", itemId, "links"] }),
      client.invalidateQueries({ queryKey: ["goal", goal.item.id, "progress"] }),
    ]);
  };
  const link = useIdempotentMutation<Goal, string>(
    (goalId, idempotencyKey) => api.goals.link(goalId, itemId, { idempotencyKey }),
    { onSuccess: settle },
  );
  const unlink = useIdempotentMutation<Goal, string>(
    (goalId, idempotencyKey) => api.goals.unlink(goalId, itemId, { idempotencyKey }),
    { onSuccess: settle },
  );
  const check = useGoalLink(({ goalId }) => {
    link.mutate(goalId);
  });
  const busy = link.isPending || unlink.isPending;
  return (
    <Card className="gap-3">
      <Text variant="small" weight={600}>
        {t("links.title")}
      </Text>
      {links.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : links.isError ? (
        <View className="flex-row items-center gap-2">
          <Text tone="danger">{t("links.loadFailed")}</Text>
          <IconButton
            icon="retry"
            label={t("items.detail.retry")}
            onPress={() => {
              void links.refetch();
            }}
          />
        </View>
      ) : links.data.length === 0 ? (
        <Text tone="muted">{t("links.none")}</Text>
      ) : (
        <View className="gap-1">
          {links.data.map((item) => (
            <LinkRow
              key={item.id}
              link={item}
              busy={busy}
              onOpen={() => {
                openItem(item.item.kind, item.item.id);
              }}
              onRemove={
                canUnlink && removableHere(kind, item)
                  ? () => {
                      unlink.mutate(item.item.id);
                    }
                  : undefined
              }
            />
          ))}
        </View>
      )}
      {link.isError || unlink.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("links.failed")}
        </Text>
      ) : null}
      {canLink ? (
        <View className="self-start">
          <Button
            title={t("links.add")}
            variant="secondary"
            size="sm"
            disabled={busy}
            onPress={() => {
              link.reset();
              unlink.reset();
              check.reset();
              setPicking(true);
            }}
          />
        </View>
      ) : null}
      {canLink && links.isSuccess ? (
        <GoalPicker
          links={links.data}
          visible={picking}
          itemId={itemId}
          onClose={() => {
            setPicking(false);
          }}
          check={check}
        />
      ) : null}
      <GoalLinkConfirm confirm={check.confirm} busy={link.isPending} />
    </Card>
  );
}
