import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import { Button, EmptyState, IconButton, Text, useBreakpoint } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, Redirect, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import { Screen } from "@/features/shell";
import type { Presence } from "@/lib/editor/collab";
import { isOwnerOnly, useItemPermissions } from "@/lib/items";

import { useOpenItem } from "@/lib/detail";

import { MovePageSheet } from "./MovePage";
import { NameSheet } from "./NameSheet";
import { PageEditor } from "./PageEditor";
import { PageLinks } from "./PageLinks";
import { PagePeople } from "./PagePeople";

/** A page of a notebook: its collaborative editor (web, T2.5.7), rename and delete. The mobile
 * editor comes with T4.2.2 (ADR-0024). In the notebook workspace (T7.6.13) it is the right-hand
 * pane, drawn without its own title; `onDeleted` then says where to go. */
export function PageScreen({
  id,
  onDeleted,
  onMoved,
}: {
  id: string;
  onDeleted?: () => void;
  /** The notebook the page now shows in, after a move (Y8); the workspace follows it. */
  onMoved?: (notebookId: string) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const { state: session } = useSession();
  const [renaming, setRenaming] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [present, setPresent] = useState<Presence[]>([]);
  const [moving, setMoving] = useState(false);
  const openItem = useOpenItem();
  const page = useQuery({ queryKey: ["page", id], queryFn: () => api.notebooks.page(id) });
  // V6: only the page's owner (the notebook's owner, Y5) deletes it (T7.7.5).
  const permissions = useItemPermissions(id);
  const canDelete = permissions?.includes("delete") ?? false;
  // V5: only the owner adds people to the page (Y7).
  const canShare = permissions?.includes("share") ?? false;
  // V3: someone who only views (a linked item's watcher, a notebook viewer) reads the page.
  // Until the permissions arrive the editor waits read-only; the server drops edits anyway.
  const canEdit = permissions?.includes("edit") ?? false;
  const me = session.status === "signedIn" ? session.user.id : null;
  const refresh = async (notebook: string) => {
    await client.invalidateQueries({ queryKey: ["page", id] });
    await client.invalidateQueries({ queryKey: ["notebook", notebook] });
  };
  const rename = useIdempotentMutation<Item, string>(
    (title, idempotencyKey) => api.items.update(id, { title }, { idempotencyKey }),
    {
      onSuccess: async () => {
        if (page.data !== undefined) await refresh(page.data.notebook_id);
        setRenaming(false);
      },
    },
  );
  const remove = useIdempotentMutation<void, string>(
    (pageId, idempotencyKey) => api.items.trash(pageId, { idempotencyKey }),
    {
      onSuccess: async () => {
        if (page.data !== undefined) await refresh(page.data.notebook_id);
        if (onDeleted !== undefined) {
          onDeleted();
          return;
        }
        const href = "/notebooks" as Href;
        router.replace(href);
      },
    },
  );

  if (page.isPending) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  if (page.isError) {
    const notFound = page.error instanceof ApiError && page.error.status === 404;
    return (
      <Screen title={t("nav.notebooks")}>
        {notFound ? (
          <EmptyState
            title={t("items.detail.notFound")}
            description={t("items.detail.notFoundHint")}
          />
        ) : (
          <EmptyState
            title={t("notebooks.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void page.refetch();
              },
            }}
          />
        )}
      </Screen>
    );
  }

  const { item } = page.data;
  // The owner moves the page; someone it was shared with moves where it shows for them (Y8).
  const canMove = canDelete || page.data.placed_in !== null;
  return (
    <Screen title={item.title}>
      <View className="gap-4">
        <View className="flex-row flex-wrap gap-2">
          {canEdit ? (
            <IconButton
              icon="rename"
              label={t("notebooks.rename")}
              onPress={() => {
                rename.reset();
                setRenaming(true);
              }}
            />
          ) : null}
          {canShare ? (
            <IconButton
              icon="share"
              label={t("notebooks.sharePage", { title: item.title })}
              onPress={() => {
                // The item details hold members, roles and the V7 preview (T3.2.5).
                openItem("item", item.id, "people");
              }}
            />
          ) : null}
          {canMove ? (
            <IconButton
              icon="move"
              label={t("notebooks.moveOf", { title: item.title })}
              onPress={() => {
                setMoving(true);
              }}
            />
          ) : null}
          {!canDelete ? null : confirming ? (
            <>
              <Button
                title={t("notebooks.confirmDelete")}
                size="sm"
                variant="danger"
                loading={remove.isPending}
                onPress={() => {
                  remove.mutate(item.id);
                }}
              />
              <IconButton
                icon="close"
                label={t("notebooks.cancel")}
                onPress={() => {
                  setConfirming(false);
                }}
              />
            </>
          ) : (
            <IconButton
              icon="delete"
              tone="danger"
              label={t("notebooks.delete")}
              onPress={() => {
                setConfirming(true);
              }}
            />
          )}
        </View>
        {remove.isError ? (
          <Text tone="danger" accessibilityRole="alert">
            {isOwnerOnly(remove.error) ? t("notebooks.ownerOnly") : t("notebooks.saveFailed")}
          </Text>
        ) : null}
        {/* Y9: one bar above the editor: linked items, then the people, those here marked. */}
        <View
          testID="page-bar"
          className="flex-row flex-wrap items-center gap-2 border-b border-border pb-2"
        >
          <PageLinks pageId={item.id} />
          <View className="flex-1" />
          <PagePeople
            notebookId={page.data.notebook_id}
            pageId={item.id}
            present={present}
            me={me}
          />
        </View>
        {session.status === "signedIn" ? (
          <PageEditor
            key={item.id}
            pageId={item.id}
            user={{ id: session.user.id, name: session.user.display_name }}
            readOnly={!canEdit}
            onPresence={setPresent}
          />
        ) : null}
      </View>
      <MovePageSheet
        page={page.data}
        ownsPage={canDelete}
        me={me}
        visible={moving}
        onClose={() => {
          setMoving(false);
        }}
        onMoved={(moved) => {
          setMoving(false);
          onMoved?.(moved.placed_in ?? moved.notebook_id);
        }}
      />
      <NameSheet
        visible={renaming}
        title={t("notebooks.rename")}
        submitLabel={t("notebooks.save")}
        initial={item.title}
        saving={rename.isPending}
        failed={rename.isError}
        onClose={() => {
          setRenaming(false);
        }}
        onSubmit={(title) => {
          rename.mutate(title);
        }}
      />
    </Screen>
  );
}

/**
 * `/pages/[id]`: on wide screens a page opens inside its notebook's workspace (T7.6.13), so old
 * links and search results land there; phones keep the page as its own screen.
 */
export function PageRoute({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const compact = useBreakpoint() === "compact";
  const page = useQuery({
    queryKey: ["page", id],
    queryFn: () => api.notebooks.page(id),
    enabled: !compact,
  });
  const notebooks = useQuery({
    queryKey: ["notebooks"],
    queryFn: () => api.notebooks.list(),
    enabled: !compact,
  });
  if (!compact && page.isSuccess && notebooks.isSuccess) {
    const notebook = page.data.placed_in ?? page.data.notebook_id;
    // A page seen only through a link (V3) has a notebook the person cannot see: the workspace
    // would fall back to another notebook, so it opens on its own instead (T7.7.49).
    if (notebooks.data.some((entry) => entry.item.id === notebook)) {
      const href =
        `/notebooks?nb=${encodeURIComponent(notebook)}&page=${encodeURIComponent(id)}` as Href;
      return <Redirect href={href} />;
    }
    return <PageScreen key={id} id={id} />;
  }
  if (!compact && (page.isPending || notebooks.isPending)) {
    return <Screen title={t("common.loading")}>{null}</Screen>;
  }
  return <PageScreen key={id} id={id} />;
}
