import { useApi } from "@secondbrain/api-client/react";
import type { AccessPreview, AccessPreviewRequest, Friend } from "@secondbrain/api-types";
import { useToast } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useCallback, useState } from "react";
import { useTranslation } from "react-i18next";

import { mergePreviews } from "@/lib/people";
import { ShareConfirmDialog } from "@/lib/share";

import { type CreationExtras, inviteRequests, linkRequests, withInviteesOnPages } from "./model";

interface Pending {
  itemId: string;
  extras: CreationExtras;
  requests: AccessPreviewRequest[];
  adjust: ((preview: AccessPreview) => AccessPreview) | undefined;
  /** The pages were linked already, because that alone gave nobody new access. */
  linked: boolean;
  key: string;
  done: () => void;
}

interface GoalStep {
  itemId: string;
  goalId: string;
  key: string;
  next: () => void;
}

/**
 * Links the chosen goal first, with its own warning when the goal has other members (D9, D12,
 * V7): a fresh item is nobody else's yet, so D8 allows it, and what follows is previewed with
 * the goal's members already there. Whatever happens to the link, the item stays.
 *
 * Then links the chosen pages and invites the chosen friends once the item exists, after one access
 * warning for all of it (V7, UX13). Cancelling the warning keeps the item without what it was
 * about. Each request's idempotency key is derived from the creation's.
 *
 * The server previews one action at a time, so an invitation previewed before the pages are
 * linked would not show that the person will see those pages. When linking alone widens nothing
 * (the usual personal item), the pages are linked first and the invitations previewed after, so
 * the warning is exact. Otherwise the warning also lists the invited people on the chosen pages,
 * erring on the side of warning.
 */
export function useShareAfterCreate(): {
  share: (itemId: string, extras: CreationExtras, key: string, done: () => void) => void;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const toast = useToast();
  const [pending, setPending] = useState<Pending | null>(null);
  const [goalStep, setGoalStep] = useState<GoalStep | null>(null);
  const [busy, setBusy] = useState(false);

  const linkAll = useCallback(
    (itemId: string, extras: CreationExtras, key: string) =>
      extras.pages.map((page) =>
        api.items.link(page.id, itemId, { idempotencyKey: `${key}-link-${page.id}` }),
      ),
    [api],
  );
  const inviteAll = useCallback(
    (itemId: string, extras: CreationExtras, key: string) =>
      extras.friendIds.map((userId) =>
        api.items.invite(
          itemId,
          { to_user: userId, role: extras.role },
          { idempotencyKey: `${key}-invite-${userId}` },
        ),
      ),
    [api],
  );

  const shareRest = useCallback(
    (itemId: string, extras: CreationExtras, key: string, done: () => void) => {
      const links = linkRequests(itemId, extras);
      const invites = inviteRequests(itemId, extras);
      const ask = (rest: Omit<Pending, "itemId" | "extras" | "key" | "done">) => {
        setPending({ itemId, extras, key, done, ...rest });
      };
      if (links.length === 0 && invites.length === 0) {
        done();
        return;
      }
      if (links.length === 0 || invites.length === 0) {
        ask({ requests: [...links, ...invites], adjust: undefined, linked: false });
        return;
      }
      const together = () => {
        ask({
          requests: [...links, ...invites],
          adjust: (preview) => withInviteesOnPages(preview, extras.pages, extras.friendIds),
          linked: false,
        });
      };
      void Promise.all(links.map((request) => api.access.preview(request)))
        .then(async (answers) => {
          if (mergePreviews(answers).items.length > 0) {
            together();
            return;
          }
          // Linking widens nothing: link now, then preview the invitations with the pages there.
          const results = await Promise.allSettled(linkAll(itemId, extras, key));
          if (results.some((result) => result.status === "rejected")) {
            toast.show({ message: t("creation.shareFailed"), tone: "danger" });
          }
          ask({ requests: invites, adjust: undefined, linked: true });
        })
        .catch(together);
    },
    [api, linkAll, t, toast],
  );

  const share = useCallback(
    (itemId: string, extras: CreationExtras, key: string, done: () => void) => {
      const next = () => {
        shareRest(itemId, extras, key, done);
      };
      if (extras.goal === null) next();
      else setGoalStep({ itemId, goalId: extras.goal.id, key, next });
    },
    [shareRest],
  );
  const confirmGoal = useCallback(() => {
    if (goalStep === null || busy) return;
    const { itemId, goalId, key, next } = goalStep;
    setBusy(true);
    void api.goals
      .link(goalId, itemId, { idempotencyKey: `${key}-goal` })
      .catch(() => {
        toast.show({ message: t("creation.goal.linkFailed"), tone: "danger" });
      })
      .then(async () => {
        await Promise.all(
          [["goal", goalId], ["item", itemId], ["today"]].map((queryKey) =>
            client.invalidateQueries({ queryKey }),
          ),
        );
        setBusy(false);
        setGoalStep(null);
        next();
      });
  }, [api, busy, client, goalStep, t, toast]);
  const cancelGoal = useCallback(() => {
    if (goalStep === null) return;
    toast.show({ message: t("creation.goal.skipped") });
    setGoalStep(null);
    goalStep.next();
  }, [goalStep, t, toast]);

  const confirm = useCallback(() => {
    if (pending === null || busy) return;
    const { itemId, extras, key, done, linked } = pending;
    setBusy(true);
    void Promise.allSettled([
      ...(linked ? [] : linkAll(itemId, extras, key)),
      ...inviteAll(itemId, extras, key),
    ]).then(async (results) => {
      if (results.some((result) => result.status === "rejected")) {
        toast.show({ message: t("creation.shareFailed"), tone: "danger" });
      }
      await client.invalidateQueries({ queryKey: ["item", itemId] });
      setBusy(false);
      setPending(null);
      done();
    });
  }, [busy, client, inviteAll, linkAll, pending, t, toast]);

  const cancel = useCallback(() => {
    if (pending === null) return;
    toast.show({
      message: pending.linked ? t("creation.invitesSkipped") : t("creation.shareSkipped"),
    });
    const { done } = pending;
    setPending(null);
    done();
  }, [pending, t, toast]);

  const friends = client.getQueryData<Friend[]>(["friends", "list"]) ?? [];
  const knownNames = Object.fromEntries(
    friends.map((friend) => [friend.user_id, friend.display_name]),
  );
  return {
    share,
    dialog: (
      <>
        <ShareConfirmDialog
          request={
            goalStep === null
              ? null
              : { action: "goal_link", goal_id: goalStep.goalId, item_id: goalStep.itemId }
          }
          knownNames={knownNames}
          confirmLabel={t("links.confirm")}
          busy={busy}
          onConfirm={confirmGoal}
          onCancel={cancelGoal}
        />
        <ShareConfirmDialog
          request={pending?.requests ?? null}
          {...(pending?.adjust !== undefined ? { adjust: pending.adjust } : {})}
          knownNames={knownNames}
          confirmLabel={t("creation.shareConfirm")}
          busy={busy}
          onConfirm={confirm}
          onCancel={cancel}
        />
      </>
    ),
  };
}
