import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { AccessPreviewRequest, NotebookPage, NotebookSummary } from "@secondbrain/api-types";
import { Button, Sheet, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { ShareConfirmDialog } from "@/lib/share";

/**
 * Notebooks `page` can move to (PRD Y8). Its owner picks among the notebooks of the page's
 * owner; anyone else among their own notebooks nobody else is in (Y7). The one it shows in now
 * is left out.
 */
export function moveTargets(
  notebooks: readonly NotebookSummary[],
  page: NotebookPage,
  ownsPage: boolean,
  me: string | null,
): NotebookSummary[] {
  const here = page.placed_in ?? page.notebook_id;
  return notebooks.filter((notebook) => {
    if (notebook.item.id === here || notebook.item.deleted_at !== null) return false;
    const owner = notebook.item.owner;
    if (ownsPage) {
      const pageOwner = page.item.owner;
      return pageOwner.type === "user"
        ? owner.type === "user" && owner.user_id === pageOwner.user_id
        : owner.type === "team" && owner.team_id === pageOwner.team_id;
    }
    return owner.type === "user" && owner.user_id === me && !notebook.shared;
  });
}

/**
 * Moves a page to another notebook (PRD Y8). The owner's move is previewed first: who gains the
 * page and who loses it (V7); the dialog asks only when someone does. Anyone else moves only
 * where the page shows for them.
 */
export function MovePageSheet({
  page,
  ownsPage,
  me,
  visible,
  onClose,
  onMoved,
}: {
  page: NotebookPage;
  ownsPage: boolean;
  me: string | null;
  visible: boolean;
  onClose: () => void;
  onMoved: (moved: NotebookPage) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const [target, setTarget] = useState<string | null>(null);
  const notebooks = useQuery({
    queryKey: ["notebooks"],
    queryFn: () => api.notebooks.list(),
    enabled: visible,
  });
  const move = useIdempotentMutation<NotebookPage, string>(
    (notebookId, idempotencyKey) =>
      api.notebooks.movePage(page.item.id, { notebook_id: notebookId }, { idempotencyKey }),
    {
      onSuccess: async (moved) => {
        setTarget(null);
        await Promise.all([
          client.invalidateQueries({ queryKey: ["page", page.item.id] }),
          client.invalidateQueries({ queryKey: ["notebook"] }),
          client.invalidateQueries({ queryKey: ["notebooks"] }),
        ]);
        onMoved(moved);
      },
      onError: () => {
        setTarget(null);
      },
    },
  );
  const targets =
    notebooks.data === undefined ? [] : moveTargets(notebooks.data, page, ownsPage, me);
  const request: AccessPreviewRequest | null =
    target === null ? null : { action: "move_page", page_id: page.item.id, notebook_id: target };

  return (
    <>
      <Sheet
        visible={visible && target === null}
        onClose={onClose}
        title={t("notebooks.moveTitle")}
        closeLabel={t("notebooks.cancel")}
      >
        <View className="gap-2">
          <Text tone="muted">
            {t(ownsPage ? "notebooks.moveHintOwner" : "notebooks.moveHintPlacement")}
          </Text>
          {notebooks.isPending ? (
            <Text tone="muted">{t("common.loading")}</Text>
          ) : notebooks.isError ? (
            <Text tone="danger">{t("notebooks.loadFailed")}</Text>
          ) : targets.length === 0 ? (
            <Text tone="muted">{t("notebooks.noMoveTargets")}</Text>
          ) : (
            targets.map((notebook) => (
              <Button
                key={notebook.item.id}
                title={notebook.item.title}
                variant="secondary"
                onPress={() => {
                  move.reset();
                  setTarget(notebook.item.id);
                }}
              />
            ))
          )}
          {move.isError ? (
            <Text tone="danger" accessibilityRole="alert">
              {t("notebooks.saveFailed")}
            </Text>
          ) : null}
        </View>
      </Sheet>
      <ShareConfirmDialog
        request={request}
        confirmLabel={t("notebooks.move")}
        busy={move.isPending}
        onConfirm={() => {
          if (target !== null && !move.isPending) move.mutate(target);
        }}
        onCancel={() => {
          setTarget(null);
        }}
      />
    </>
  );
}
