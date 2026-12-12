import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { AccessPreviewRequest, Friend, InvitationRole, Item } from "@secondbrain/api-types";
import { Button, IconButton, Sheet, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { FriendPicker } from "@/lib/people";
import { ShareConfirmDialog } from "@/lib/share";

import { canTransfer, invitable, rolesFor } from "./members";

interface Choice {
  friends: Friend[];
  role: InvitationRole;
}

/** One invitation per chosen friend; each key is derived from the action's, so a retry does not invite twice. */
async function inviteAll(
  api: ReturnType<typeof useApi>,
  itemId: string,
  { friends, role }: Choice,
  idempotencyKey: string,
): Promise<void> {
  const results = await Promise.allSettled(
    friends.map((friend) =>
      api.items.invite(
        itemId,
        { to_user: friend.user_id, role },
        { idempotencyKey: `${idempotencyKey}-${friend.user_id}` },
      ),
    ),
  );
  // Some may have gone through; the first failure says why.
  const failed = results.find((result) => result.status === "rejected");
  if (failed !== undefined) throw failed.reason as Error;
}

/**
 * An item's members (PRD N2, V5): roles, the owner's pending invitations, inviting friends after
 * the access preview (V7, G5), removing a member, leaving, and handing the item to a member
 * (N5). Several friends are picked at once and get one warning and one approval (UX13).
 */
export function MembersSection({ item, me }: { item: Item; me: string | null }) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const key = ["item", item.id, "members"] as const;
  const members = useQuery({ queryKey: key, queryFn: () => api.items.members(item.id) });
  const roles = rolesFor(item.kind);
  const canInvite =
    members.data?.can_manage === true && item.deleted_at === null && roles.length > 0;
  const friends = useQuery({
    queryKey: ["friends", "list"],
    queryFn: () => api.friends.list(),
    enabled: canInvite,
  });
  const [picking, setPicking] = useState(false);
  const [role, setRole] = useState<InvitationRole | null>(null);
  const [choice, setChoice] = useState<Choice | null>(null);
  // A fresh picker (empty search and choice) each time the sheet opens.
  const [pickerKey, setPickerKey] = useState(0);
  // The member the owner is about to hand the item to (N5).
  const [heir, setHeir] = useState<{ userId: string; name: string } | null>(null);
  const transferable = canTransfer(item, me);
  const refresh = () =>
    Promise.all([
      client.invalidateQueries({ queryKey: key }),
      client.invalidateQueries({ queryKey: ["item", item.id, "access"] }),
    ]);

  const invite = useIdempotentMutation<void, Choice>(
    (chosen, idempotencyKey) => inviteAll(api, item.id, chosen, idempotencyKey),
    {
      onSuccess: async () => {
        setChoice(null);
        setPicking(false);
        await refresh();
      },
      // Some may have gone through; the list shows who is invited now.
      onError: async () => {
        setChoice(null);
        await refresh();
      },
    },
  );
  const transfer = useIdempotentMutation<void, string>(
    (userId, idempotencyKey) =>
      api.items.transferOwnership(item.id, { user_id: userId }, { idempotencyKey }),
    {
      onSuccess: async () => {
        setHeir(null);
        // The owner, the roles and what the caller may do have all changed.
        await Promise.all([
          client.invalidateQueries({ queryKey: ["item", item.id] }),
          client.invalidateQueries({ queryKey: ["items"] }),
        ]);
      },
    },
  );
  const remove = useIdempotentMutation<unknown, string>(
    (userId, idempotencyKey) => api.items.removeMember(item.id, userId, { idempotencyKey }),
    { onSuccess: refresh },
  );

  // Stable per choice: the dialog runs a choice with nothing to warn about only once.
  const requests = useMemo<AccessPreviewRequest[] | null>(
    () =>
      choice === null
        ? null
        : choice.friends.map((friend) => ({
            action: "add_member",
            item_id: item.id,
            user_id: friend.user_id,
            role: choice.role,
          })),
    [choice, item.id],
  );

  if (!members.isSuccess) {
    return null;
  }
  const chosenRole = role ?? roles[0] ?? null;
  const candidates = friends.isSuccess ? invitable(friends.data, members.data) : [];
  const knownNames = Object.fromEntries(
    (choice?.friends ?? []).map((friend) => [friend.user_id, friend.display_name]),
  );
  return (
    <View className="gap-2">
      <Text variant="small" weight={600} tone="muted">
        {t("members.title")}
      </Text>
      {members.data.synced_with.length > 0 ? (
        <Text variant="meta" accessibilityRole="alert">
          {t("members.synced", {
            titles: members.data.synced_with.map((synced) => synced.title).join(", "),
          })}
        </Text>
      ) : null}
      {members.data.members.map((member) => {
        const isOwner = member.roles.includes("owner");
        const isMe = member.user_id === me;
        const roleNames = member.roles.map((r) => t(`items.roles.${r}`)).join(", ");
        // D9: on the item through a goal; nobody removes them, nor can they leave, while they
        // stay on the goal.
        const label = member.via_goal ? t("members.viaGoal", { roles: roleNames }) : roleNames;
        return (
          <View key={member.user_id} className="flex-row items-center justify-between gap-2">
            <View className="flex-1">
              <Text numberOfLines={1}>
                {isMe ? t("members.you", { name: member.display_name }) : member.display_name}
              </Text>
              <Text variant="meta" tone="muted">
                {label}
              </Text>
            </View>
            {!isOwner && transferable && !isMe ? (
              <Button
                title={t("members.makeOwner")}
                accessibilityLabel={t("members.makeOwnerOf", { name: member.display_name })}
                variant="ghost"
                size="sm"
                disabled={transfer.isPending}
                onPress={() => {
                  transfer.reset();
                  setHeir({ userId: member.user_id, name: member.display_name });
                }}
              />
            ) : null}
            {!isOwner && !member.via_goal && (members.data.can_manage || isMe) ? (
              <Button
                title={isMe ? t("members.leave") : t("members.remove")}
                accessibilityLabel={
                  isMe ? t("members.leave") : t("members.removeOf", { name: member.display_name })
                }
                variant="ghost"
                size="sm"
                disabled={remove.isPending}
                onPress={() => {
                  remove.mutate(member.user_id);
                }}
              />
            ) : null}
          </View>
        );
      })}
      {members.data.pending.map((pending) => (
        <View key={pending.invitation_id} className="gap-0.5">
          <Text numberOfLines={1}>{pending.display_name}</Text>
          <Text variant="meta" tone="muted">
            {t("members.pending", { role: t(`items.roles.${pending.role}`) })}
          </Text>
        </View>
      ))}
      {remove.isError ? <Text tone="danger">{t("members.failed")}</Text> : null}
      {canInvite ? (
        <View className="self-start">
          <IconButton
            icon="personAdd"
            tone="primary"
            label={t("members.add")}
            onPress={() => {
              invite.reset();
              setPickerKey((k) => k + 1);
              setPicking(true);
            }}
          />
        </View>
      ) : null}

      <Sheet
        visible={picking && choice === null}
        onClose={() => {
          setPicking(false);
        }}
        title={t("members.add")}
        closeLabel={t("tags.close")}
      >
        <View className="gap-3">
          <Text variant="small" weight={600}>
            {t("members.role")}
          </Text>
          <View className="flex-row flex-wrap gap-2">
            {roles.map((r) => (
              <Pressable
                key={r}
                accessibilityRole="radio"
                accessibilityState={{ selected: chosenRole === r }}
                accessibilityLabel={t(`items.roles.${r}`)}
                onPress={() => {
                  setRole(r);
                }}
                className={`rounded-full border px-3 py-1.5 ${
                  chosenRole === r ? "border-primary bg-primary/10" : "border-border"
                }`}
              >
                <Text>{t(`items.roles.${r}`)}</Text>
              </Pressable>
            ))}
          </View>
          <Text variant="small" weight={600}>
            {t("members.friends")}
          </Text>
          <FriendPicker
            key={pickerKey}
            friends={candidates}
            loading={friends.isPending}
            emptyText={t("members.noFriends")}
            confirmLabel={t("members.invite")}
            onConfirm={(chosen) => {
              if (chosenRole !== null) setChoice({ friends: chosen, role: chosenRole });
            }}
          />
        </View>
      </Sheet>

      <ShareConfirmDialog
        request={requests}
        knownNames={knownNames}
        confirmLabel={t("members.invite")}
        busy={invite.isPending}
        onConfirm={() => {
          if (choice !== null) invite.mutate(choice);
        }}
        onCancel={() => {
          setChoice(null);
        }}
      />
      {invite.isError ? <Text tone="danger">{t("members.failed")}</Text> : null}

      <Sheet
        visible={heir !== null}
        onClose={() => {
          setHeir(null);
        }}
        title={t("members.transferTitle")}
        closeLabel={t("tags.close")}
        footer={
          <Button
            title={t("members.transferConfirm")}
            loading={transfer.isPending}
            disabled={transfer.isPending}
            onPress={() => {
              if (heir !== null) transfer.mutate(heir.userId);
            }}
          />
        }
      >
        <View className="gap-2">
          <Text>{t("members.transferBody", { name: heir?.name ?? "", title: item.title })}</Text>
          <Text variant="meta" tone="muted">
            {t("members.transferHint")}
          </Text>
          {transfer.isError ? (
            <Text tone="danger" accessibilityRole="alert">
              {t("members.failed")}
            </Text>
          ) : null}
        </View>
      </Sheet>
    </View>
  );
}
