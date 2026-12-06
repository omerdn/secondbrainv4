import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Goal, GoalLink, GoalPendingAccess } from "@secondbrain/api-types";
import { Button, Card, Icon, IconButton, Input, Sheet, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { kindLabel } from "@/lib/items";
import { GoalLinkConfirm, GoalLinkRowNote, useGoalLink } from "@/lib/links";

import { equalShares, LINKABLE_KINDS, linkCandidates } from "./model";

/** Link and unlink mutations; each answer is the goal as it now is. */
function useGoalLinks(goal: Goal) {
  const api = useApi();
  const client = useQueryClient();
  const id = goal.item.id;
  const settle = (next: Goal) => {
    client.setQueryData(["goal", id], next);
    // The linked-objects box under the tags lists the same links (UX12).
    return Promise.all([
      client.invalidateQueries({ queryKey: ["goal", id, "progress"] }),
      client.invalidateQueries({ queryKey: ["item", id, "links"] }),
    ]);
  };
  const link = useIdempotentMutation<Goal, { itemId: string }>(
    ({ itemId }, idempotencyKey) => api.goals.link(id, itemId, { idempotencyKey }),
    { onSuccess: settle },
  );
  const unlink = useIdempotentMutation<Goal, { itemId: string }>(
    ({ itemId }, idempotencyKey) => api.goals.unlink(id, itemId, { idempotencyKey }),
    { onSuccess: settle },
  );
  return { link, unlink };
}

function LinkRow({
  link,
  share,
  editable,
  onRemove,
  busy,
  waiting,
  names,
}: {
  link: GoalLink;
  share: number | undefined;
  editable: boolean;
  onRemove: () => void;
  busy: boolean;
  waiting: readonly GoalPendingAccess[];
  names: ReadonlyMap<string, string>;
}) {
  const { t } = useTranslation();
  return (
    <View className="gap-2 border-t border-border pt-3">
      <View className="flex-row items-center justify-between gap-2">
        <View className="flex-1 gap-0.5">
          <Text variant="caption" tone="muted">
            {t(`items.kinds.${kindLabel(link.item.kind)}`)}
          </Text>
          <Text className="font-semibold" numberOfLines={2}>
            {link.item.title}
          </Text>
          {link.contributes ? (
            share !== undefined ? (
              <Text variant="caption" tone="muted">
                {t("goals.share", { percent: Math.round(share * 100) })}
              </Text>
            ) : null
          ) : (
            <Text variant="caption" tone="muted">
              {t("goals.pageNote")}
            </Text>
          )}
        </View>
        {editable ? (
          <IconButton
            icon="remove"
            tone="danger"
            label={t("goals.remove")}
            accessibilityLabel={t("goals.removeOf", { title: link.item.title })}
            disabled={busy}
            onPress={onRemove}
          />
        ) : null}
      </View>
      <WaitingPeople title={link.item.title} waiting={waiting} names={names} />
    </View>
  );
}

/**
 * People on the goal who cannot see this item yet and wait for its owner (D10): an initial with
 * a yellow triangle, pressed to say so (no hover, ADR-0012). Only items the viewer sees are
 * listed by the server, so nothing leaks (V9).
 */
function WaitingPeople({
  title,
  waiting,
  names,
}: {
  title: string;
  waiting: readonly GoalPendingAccess[];
  names: ReadonlyMap<string, string>;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState<string | null>(null);
  if (waiting.length === 0) {
    return null;
  }
  return (
    <View className="gap-1">
      <View className="flex-row flex-wrap gap-2">
        {waiting.map(({ user_id: user }) => {
          const name = names.get(user) ?? t("goals.someone");
          return (
            <Pressable
              key={user}
              accessibilityRole="button"
              accessibilityLabel={t("goals.waiting", { name, title })}
              accessibilityState={{ expanded: open === user }}
              onPress={() => {
                setOpen((current) => (current === user ? null : user));
              }}
              className="flex-row items-center gap-1 rounded-full border border-warning px-2 py-0.5"
            >
              <Text variant="caption">{name.slice(0, 1).toLocaleUpperCase()}</Text>
              <Icon icon="waiting" size={14} tone="warning" />
            </Pressable>
          );
        })}
      </View>
      {open === null ? null : (
        <Text variant="caption" tone="muted">
          {t("goals.waiting", { name: names.get(open) ?? t("goals.someone"), title })}
        </Text>
      )}
    </View>
  );
}

/** Picks a task, routine, tracker or page to link (PRD D2). No hover: rows are pressed. */
function LinkPicker({
  goal,
  visible,
  onClose,
  check,
}: {
  goal: Goal;
  visible: boolean;
  onClose: () => void;
  check: ReturnType<typeof useGoalLink>;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [query, setQuery] = useState("");
  const items = useQuery({
    queryKey: ["goal-candidates"],
    enabled: visible,
    queryFn: () => api.items.filter({ kinds: [...LINKABLE_KINDS] }, { limit: 200 }),
  });
  const candidates = items.isSuccess ? linkCandidates(items.data.items, goal.links, query) : [];
  return (
    <Sheet
      visible={visible}
      onClose={onClose}
      title={t("goals.pickerTitle")}
      closeLabel={t("tags.close")}
    >
      <View className="gap-3">
        <Input
          label={t("goals.search")}
          value={query}
          onChangeText={setQuery}
          autoCapitalize="none"
        />
        {items.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : items.isError ? (
          <IconButton
            icon="retry"
            label={t("items.detail.retry")}
            onPress={() => {
              void items.refetch();
            }}
          />
        ) : candidates.length === 0 ? (
          <Text tone="muted">{t("goals.noCandidates")}</Text>
        ) : null}
        {check.failed ? (
          <Text tone="danger" accessibilityRole="alert">
            {t("goals.linkFailed")}
          </Text>
        ) : null}
        {!items.isSuccess || candidates.length === 0
          ? null
          : candidates.map((item) => {
              const kind = t(`items.kinds.${kindLabel(item.kind)}`);
              return (
                <Pressable
                  key={item.id}
                  accessibilityRole="button"
                  accessibilityLabel={`${kind}: ${item.title}`}
                  disabled={check.checking !== null}
                  onPress={() => {
                    void check
                      .pick(item.id, { goalId: goal.item.id, itemId: item.id })
                      .then((ok) => {
                        if (ok) onClose();
                      });
                  }}
                  className="gap-0.5 rounded-md border border-border p-3"
                >
                  <Text variant="caption" tone="muted">
                    {kind}
                  </Text>
                  <Text>{item.title}</Text>
                  <GoalLinkRowNote
                    refusal={check.refusals[item.id]}
                    checking={check.checking === item.id}
                  />
                </Pressable>
              );
            })}
      </View>
    </Sheet>
  );
}

/** The goal's linked items with their equal shares (PRD D2, D3). */
export function GoalLinks({ goal }: { goal: Goal }) {
  const { t } = useTranslation();
  const { link, unlink } = useGoalLinks(goal);
  const [picking, setPicking] = useState(false);
  const check = useGoalLink(({ itemId }) => {
    link.mutate({ itemId });
  });
  const editable = goal.item.deleted_at === null && goal.item.archived_at === null;
  const shares = equalShares(goal.links);
  const api = useApi();
  // Names of whoever waits, from the goal's members (D10); asked only when someone waits.
  const members = useQuery({
    queryKey: ["item", goal.item.id, "members"],
    queryFn: () => api.items.members(goal.item.id),
    enabled: goal.pending_access.length > 0,
  });
  const names = new Map(
    (members.data?.members ?? []).map((member) => [member.user_id, member.display_name]),
  );
  const busy = link.isPending || unlink.isPending;
  return (
    <Card className="gap-3">
      <View className="flex-row items-center justify-between gap-2">
        <Text variant="label">{t("goals.links")}</Text>
        {editable ? (
          <Button
            title={t("goals.addLink")}
            size="sm"
            onPress={() => {
              link.reset();
              check.reset();
              setPicking(true);
            }}
          />
        ) : null}
      </View>
      {goal.links.length === 0 ? <Text tone="muted">{t("goals.noLinks")}</Text> : null}
      {goal.links.map((item) => (
        <LinkRow
          key={item.item.id}
          link={item}
          share={shares.get(item.item.id)}
          editable={editable}
          busy={busy}
          waiting={goal.pending_access.filter((p) => p.item_id === item.item.id)}
          names={names}
          onRemove={() => {
            unlink.mutate({ itemId: item.item.id });
          }}
        />
      ))}
      {link.isError || unlink.isError ? (
        <Text tone="danger" accessibilityRole="alert">
          {t("goals.linkFailed")}
        </Text>
      ) : null}
      <LinkPicker
        goal={goal}
        visible={picking}
        onClose={() => {
          setPicking(false);
        }}
        check={check}
      />
      <GoalLinkConfirm confirm={check.confirm} busy={link.isPending} />
    </Card>
  );
}
