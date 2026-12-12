import { ApiError } from "@secondbrain/api-client";
import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item } from "@secondbrain/api-types";
import {
  Button,
  EmptyState,
  Icon,
  IconButton,
  Menu,
  type MenuEntry,
  Text,
  themes,
  useBreakpoint,
  useMenu,
  useScheme,
} from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, Redirect, useRouter } from "expo-router";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { ScrollView, View } from "react-native";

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
 * pane (design: Defter): `notebook` names the notebook it is open in, and `onDeleted` says where
 * to go. */
export function PageScreen({
  id,
  onDeleted,
  onMoved,
  notebook,
}: {
  id: string;
  /** Set in the notebook workspace: the page fills the pane instead of drawing a screen. */
  notebook?: string | undefined;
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
  const [linking, setLinking] = useState(false);
  const menu = useMenu();
  const c = themes[useScheme()];
  const pane = notebook !== undefined;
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
  // V4: linking is the owner's; without it the "/" menu does not offer it.
  const canLink = permissions?.includes("link") ?? false;
  const me = session.status === "signedIn" ? session.user.id : null;
  const refresh = async (notebookId: string) => {
    await client.invalidateQueries({ queryKey: ["page", id] });
    await client.invalidateQueries({ queryKey: ["notebook", notebookId] });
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

  const frame = (title: string, children: ReactNode) =>
    pane ? (
      <View className="flex-1 justify-center p-8">{children}</View>
    ) : (
      <Screen title={title}>{children}</Screen>
    );
  if (page.isPending) {
    return frame(
      t("common.loading"),
      pane ? <Text tone="muted">{t("common.loading")}</Text> : null,
    );
  }
  if (page.isError) {
    const notFound = page.error instanceof ApiError && page.error.status === 404;
    return frame(
      t("nav.notebooks"),
      notFound ? (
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
      ),
    );
  }

  const { item } = page.data;
  // The owner moves the page; someone it was shared with moves where it shows for them (Y8).
  const canMove = canDelete || page.data.placed_in !== null;
  const startRename = () => {
    rename.reset();
    setRenaming(true);
  };
  const openPeople = () => {
    // The item details hold members, roles and the V7 preview (T3.2.5).
    openItem("item", item.id, "people");
  };
  const confirmDelete = (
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
  );
  const failure = remove.isError ? (
    <Text tone="danger" accessibilityRole="alert">
      {isOwnerOnly(remove.error) ? t("notebooks.ownerOnly") : t("notebooks.saveFailed")}
    </Text>
  ) : null;
  const links = <PageLinks pageId={item.id} picking={linking} onPicking={setLinking} />;
  const people = (
    <PagePeople notebookId={page.data.notebook_id} pageId={item.id} present={present} me={me} />
  );
  const editor =
    session.status === "signedIn" ? (
      <PageEditor
        key={item.id}
        pageId={item.id}
        user={{ id: session.user.id, name: session.user.display_name }}
        readOnly={!canEdit}
        onPresence={setPresent}
        onLinkItem={
          canLink
            ? () => {
                setLinking(true);
              }
            : undefined
        }
      />
    ) : null;
  const sheets = (
    <>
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
    </>
  );

  if (pane) {
    const entries: MenuEntry[] = [
      ...(canEdit
        ? [
            {
              label: t("notebooks.rename"),
              onPress: startRename,
              icon: <Icon icon="rename" size={16} />,
            },
          ]
        : []),
      ...(canMove
        ? [
            {
              label: t("notebooks.move"),
              onPress: () => {
                setMoving(true);
              },
              icon: <Icon icon="move" size={16} />,
            },
          ]
        : []),
      ...(canDelete
        ? [
            "separator" as const,
            {
              label: t("notebooks.delete"),
              danger: true,
              onPress: () => {
                setConfirming(true);
              },
              icon: <Icon icon="delete" size={16} tone="danger" />,
            },
          ]
        : []),
    ];
    return (
      <View className="flex-1" style={{ backgroundColor: c.surface }}>
        {/* Y9: this bar stays put while the page scrolls under it. */}
        <View
          testID="page-bar"
          style={{
            paddingHorizontal: 24,
            paddingVertical: 9,
            gap: 6,
            borderBottomWidth: 1,
            borderColor: c.divider,
          }}
        >
          <View className="flex-row flex-wrap items-center" style={{ gap: 12, minHeight: 38 }}>
            <View
              role="navigation"
              aria-label={t("notebooks.location")}
              className="flex-row items-center"
              style={{ gap: 6, flexGrow: 1, flexShrink: 1, flexBasis: 160, minWidth: 0 }}
            >
              <Text variant="small" tone="muted" numberOfLines={1} style={{ flexShrink: 1 }}>
                {notebook}
              </Text>
              <Icon icon="forward" size={14} />
              <Text variant="small" weight={600} numberOfLines={1} style={{ flexShrink: 1 }}>
                {item.title}
              </Text>
            </View>
            {people}
            {confirming ? (
              confirmDelete
            ) : (
              <>
                {canShare ? (
                  <Button
                    title={t("notebooks.share")}
                    accessibilityLabel={t("notebooks.sharePage", { title: item.title })}
                    variant="secondary"
                    size="sm"
                    leading={<Icon icon="share" size={15} color={c.ink} />}
                    onPress={openPeople}
                  />
                ) : null}
                {entries.length === 0 ? null : (
                  <View ref={menu.anchorRef} collapsable={false}>
                    <IconButton icon="more" label={t("notebooks.pageMore")} onPress={menu.show} />
                  </View>
                )}
              </>
            )}
          </View>
          <View className="flex-row flex-wrap items-center" style={{ gap: 8 }}>
            {links}
            <IconButton
              icon="tag"
              size="sm"
              variant="labeled"
              shortLabel={t("nav.tags")}
              label={t("notebooks.tagsOf", { title: item.title })}
              onPress={() => {
                openItem("item", item.id, "settings");
              }}
            />
          </View>
        </View>
        <ScrollView
          className="flex-1"
          contentContainerStyle={{
            paddingHorizontal: 32,
            paddingTop: 56,
            paddingBottom: 80,
            alignItems: "center",
          }}
        >
          <View style={{ width: "100%", maxWidth: 720, gap: 16 }}>
            {failure}
            <Text variant="display" accessibilityRole="header">
              {item.title}
            </Text>
            {editor}
          </View>
        </ScrollView>
        <Menu
          visible={menu.open}
          onClose={menu.hide}
          anchorRef={menu.anchorRef}
          label={t("notebooks.pageMore")}
          entries={entries}
        />
        {sheets}
      </View>
    );
  }

  return (
    <Screen title={item.title}>
      <View className="gap-4">
        <View className="flex-row flex-wrap gap-2">
          {canEdit ? (
            <IconButton icon="rename" label={t("notebooks.rename")} onPress={startRename} />
          ) : null}
          {canShare ? (
            <IconButton
              icon="share"
              label={t("notebooks.sharePage", { title: item.title })}
              onPress={openPeople}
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
            confirmDelete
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
        {failure}
        {/* Y9: one bar above the editor: linked items, then the people, those here marked. */}
        <View
          testID="page-bar"
          className="flex-row flex-wrap items-center gap-2 border-b border-border pb-2"
        >
          {links}
          <View className="flex-1" />
          {people}
        </View>
        {editor}
      </View>
      {sheets}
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
