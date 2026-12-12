import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { NotebookSummary } from "@secondbrain/api-types";
import { Button, Card, EmptyState, IconButton, Text, useBreakpoint } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useLocalSearchParams, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { Screen } from "@/features/shell";
import { useOpenItem } from "@/lib/detail";
import { isOwnerOnly, useItemPermissions } from "@/lib/items";
import { TagFilterEmpty, useTagFiltered } from "@/lib/tag-filter";

import { useNotebookNaming } from "./naming";
import { NotebookWorkspace } from "./NotebookWorkspace";

/**
 * Notebooks (PRD Y1, §6.6). Wide screens: the notebook workspace with its own page menu
 * (T7.6.13). Phones: the notebooks as a tree of their pages, each page its own screen.
 */
export function NotebooksScreen() {
  const compact = useBreakpoint() === "compact";
  const { nb, page } = useLocalSearchParams<{ nb?: string; page?: string }>();
  if (!compact) return <NotebookWorkspace notebookId={nb} pageId={page} />;
  return <NotebookTree initiallyOpen={nb} />;
}

/** Phones: the user's notebooks as a tree of their pages: create, rename, delete, navigate. */
function NotebookTree({ initiallyOpen }: { initiallyOpen?: string | undefined }) {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const openItem = useOpenItem();
  const [expanded, setExpanded] = useState<Set<string>>(
    new Set(initiallyOpen === undefined ? [] : [initiallyOpen]),
  );
  const notebooks = useQuery({ queryKey: ["notebooks"], queryFn: () => api.notebooks.list() });
  const shown = useTagFiltered(notebooks.data, (notebook) => notebook.item.id);

  const openPage = (id: string) => {
    const href = `/pages/${encodeURIComponent(id)}` as Href;
    router.push(href);
  };
  const toggle = (id: string) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };
  const naming = useNotebookNaming({
    onNotebookCreated: (notebook) => {
      setExpanded((current) => new Set(current).add(notebook.item.id));
    },
    onPageCreated: (page) => {
      openPage(page.item.id);
    },
  });

  return (
    <Screen title={t("nav.notebooks")}>
      {notebooks.isPending ? (
        <Text tone="muted">{t("common.loading")}</Text>
      ) : notebooks.isError ? (
        <EmptyState
          title={t("notebooks.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void notebooks.refetch();
            },
          }}
        />
      ) : (
        <View className="gap-3">
          <View className="self-start">
            <IconButton
              icon="notebookAdd"
              tone="primary"
              variant="labeled"
              label={t("notebooks.newNotebook")}
              onPress={() => {
                naming.start({ kind: "notebook" });
              }}
            />
          </View>
          {notebooks.data.length > 0 && shown.length === 0 ? <TagFilterEmpty /> : null}
          {shown.map((notebook) => (
            <NotebookNode
              key={notebook.item.id}
              notebook={notebook}
              expanded={expanded.has(notebook.item.id)}
              onToggle={() => {
                toggle(notebook.item.id);
              }}
              onAddPage={() => {
                naming.start({ kind: "page", notebook: notebook.item });
              }}
              onRename={() => {
                naming.start({ kind: "rename", item: notebook.item });
              }}
              onDeleted={() => naming.refresh()}
              onOpenPage={openPage}
              onShare={() => {
                // The item details hold members, roles and the V7 preview (T3.2.5).
                openItem("item", notebook.item.id, "people");
              }}
            />
          ))}
        </View>
      )}
      {naming.sheet}
    </Screen>
  );
}

/** One notebook with its pages when expanded. */
function NotebookNode({
  notebook,
  expanded,
  onToggle,
  onAddPage,
  onRename,
  onDeleted,
  onOpenPage,
  onShare,
}: {
  notebook: NotebookSummary;
  expanded: boolean;
  onToggle: () => void;
  onAddPage: () => void;
  onRename: () => void;
  onDeleted: () => Promise<void>;
  onOpenPage: (id: string) => void;
  /** Members and invitations, with the access preview (V7). */
  onShare: () => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const [confirming, setConfirming] = useState(false);
  const { item } = notebook;
  const detail = useQuery({
    queryKey: ["notebook", item.id],
    queryFn: () => api.notebooks.get(item.id),
    enabled: expanded,
  });
  const remove = useIdempotentMutation<void, string>(
    (id, idempotencyKey) => api.items.trash(id, { idempotencyKey }),
    { onSuccess: onDeleted },
  );
  // V6: only the owner deletes (T7.7.5).
  const canDelete = useItemPermissions(item.id)?.includes("delete") ?? false;

  return (
    <Card className="gap-2">
      <Pressable
        accessibilityRole="button"
        accessibilityState={{ expanded }}
        accessibilityLabel={t(expanded ? "notebooks.collapse" : "notebooks.expand", {
          notebook: item.title,
        })}
        onPress={onToggle}
        className="flex-row items-center gap-2"
      >
        <Text>{expanded ? "▾" : "▸"}</Text>
        <Text weight={600} className="flex-1">
          {item.title}
        </Text>
        {notebook.shared ? (
          <View className="rounded-full bg-primary/15 px-2 py-0.5">
            <Text variant="meta" weight={600} className="text-primary">
              {t("notebooks.shared")}
            </Text>
          </View>
        ) : null}
        {notebook.is_default ? (
          <Text variant="small" tone="muted">
            {t("notebooks.default")}
          </Text>
        ) : null}
      </Pressable>
      {expanded ? (
        <View className="gap-1 pl-6">
          {detail.isPending ? (
            <Text tone="muted">{t("common.loading")}</Text>
          ) : detail.isError ? (
            <Text tone="danger">{t("notebooks.loadFailed")}</Text>
          ) : detail.data.pages.length === 0 ? (
            <Text tone="muted">{t("notebooks.noPages")}</Text>
          ) : (
            detail.data.pages.map((page) => (
              <Pressable
                key={page.item.id}
                accessibilityRole="link"
                accessibilityLabel={page.item.title}
                onPress={() => {
                  onOpenPage(page.item.id);
                }}
                className="rounded-md px-2 py-1.5 active:opacity-70"
              >
                <Text>{page.item.title}</Text>
              </Pressable>
            ))
          )}
        </View>
      ) : null}
      <View className="flex-row flex-wrap gap-2">
        <IconButton
          icon="pageAdd"
          tone="primary"
          variant="labeled"
          label={t("notebooks.newPage")}
          accessibilityLabel={t("notebooks.newPageIn", { notebook: item.title })}
          onPress={onAddPage}
        />
        <IconButton
          icon="rename"
          label={t("notebooks.rename")}
          accessibilityLabel={t("notebooks.renameOf", { title: item.title })}
          onPress={onRename}
        />
        <IconButton
          icon="share"
          label={t("notebooks.share")}
          accessibilityLabel={t("notebooks.shareOf", { title: item.title })}
          onPress={onShare}
        />
        {notebook.is_default || !canDelete ? null : confirming ? (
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
            accessibilityLabel={t("notebooks.deleteOf", { title: item.title })}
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
    </Card>
  );
}
