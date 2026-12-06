import { useApi } from "@secondbrain/api-client/react";
import type { AccessPreviewRequest } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { ShareConfirmDialog } from "@/lib/share";

import { type GoalLinkRefusal, goalLinkRefusal } from "./model";

interface Pair {
  goalId: string;
  itemId: string;
}

/**
 * Linking an item to a goal (PRD D8, D9, V7). A picked row is checked first: a link D8 refuses
 * shows its reason under that row (UX2) and the picker stays open. An allowed one closes the
 * picker and goes through {@link GoalLinkConfirm}, which warns who will start seeing the item
 * through the goal before it is linked.
 */
export function useGoalLink(onLink: (pair: Pair) => void) {
  const api = useApi();
  const [refusals, setRefusals] = useState<Readonly<Record<string, GoalLinkRefusal>>>({});
  const [checking, setChecking] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [pending, setPending] = useState<Pair | null>(null);
  /** Checks `pair`, keyed by the picked row; `true` once it is on its way to the warning. */
  const pick = async (key: string, pair: Pair): Promise<boolean> => {
    setChecking(key);
    setFailed(false);
    try {
      await api.access.preview({ action: "goal_link", goal_id: pair.goalId, item_id: pair.itemId });
      setPending(pair);
      return true;
    } catch (error) {
      const refusal = goalLinkRefusal(error);
      if (refusal === undefined) {
        setFailed(true);
      } else {
        setRefusals((current) => ({ ...current, [key]: refusal }));
      }
      return false;
    } finally {
      setChecking(null);
    }
  };
  // One object per pick: the dialog runs an allowed link once per request.
  const request = useMemo<AccessPreviewRequest | null>(
    () =>
      pending === null
        ? null
        : { action: "goal_link", goal_id: pending.goalId, item_id: pending.itemId },
    [pending],
  );
  const confirm = {
    request,
    onConfirm: () => {
      if (pending !== null) {
        onLink(pending);
      }
      setPending(null);
    },
    onCancel: () => {
      setPending(null);
    },
  };
  const reset = () => {
    setRefusals({});
    setFailed(false);
  };
  return { pick, refusals, checking, failed, confirm, reset };
}

/** The V7 warning before a link to a goal opens the item to the goal's members (D9). */
export function GoalLinkConfirm({
  confirm,
  busy,
}: {
  confirm: ReturnType<typeof useGoalLink>["confirm"];
  busy: boolean;
}) {
  const { t } = useTranslation();
  return (
    <ShareConfirmDialog
      request={confirm.request}
      confirmLabel={t("links.confirm")}
      onConfirm={confirm.onConfirm}
      onCancel={confirm.onCancel}
      busy={busy}
    />
  );
}

/** The reason under a picked row, or the checking note. */
export function GoalLinkRowNote({
  refusal,
  checking,
}: {
  refusal: GoalLinkRefusal | undefined;
  checking: boolean;
}) {
  const { t } = useTranslation();
  if (checking) {
    return (
      <Text variant="caption" tone="muted">
        {t("links.checking")}
      </Text>
    );
  }
  return refusal === undefined ? null : (
    <Text variant="caption" tone="danger" accessibilityRole="alert">
      {t(`links.refusals.${refusal}`)}
    </Text>
  );
}
