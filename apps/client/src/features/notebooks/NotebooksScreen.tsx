import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { Item, Notebook, NotebookPage, NotebookSummary } from "@secondbrain/api-types";
import { Button, Card, EmptyState, IconButton, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { Screen } from "@/features/shell";
import { useOpenItem } from "@/lib/detail";
import { TagFilterEmpty, useTagFiltered } from "@/lib/tag-filter";
import { attachTags, useAttachWarning } from "@/lib/tags";

import { NameSheet } from "./NameSheet";

/** What the name sheet is open for. */
type Naming =
  { kind: "notebook" } | { kind: "page"; notebook: Item } | { kind: "rename"; item: Item };

/** The user's notebooks as a tree of their pages (PRD Y1): create, rename, delete, navigate. */
export function NotebooksScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const openItem = useOpenItem();
  const [naming, setNaming] = useState<Naming | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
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
  const refresh = async (notebook?: string) => {
    await client.invalidateQueries({ queryKey: ["notebooks"] });
    if (notebook !== undefined) {
      await client.invalidateQueries({ queryKey: ["notebook", notebook] });
    }
  };

  const warnUntagged = useAttachWarning();
  const createNotebook = useIdempotentMutation<Notebook, { title: string; tagIds: string[] }>(
    async ({ title, tagIds }, idempotencyKey) => {
      const notebook = await api.notebooks.create({ title }, { idempotencyKey });
      warnUntagged(await attachTags(api, notebook.item.id, tagIds, idempotencyKey));
      return notebook;
    },
    {
      onSuccess: async (notebook) => {
        await refresh();
        setNaming(null);
        setExpanded((current) => new Set(current).add(notebook.item.id));
      },
    },
  );
  const createPage = useIdempotentMutation<
    NotebookPage,
    { notebook: string; title: string; tagIds: string[] }
  >(
    async ({ notebook, title, tagIds }, idempotencyKey) => {
      const page = await api.notebooks.createPage(notebook, { title }, { idempotencyKey });
      warnUntagged(await attachTags(api, page.item.id, tagIds, idempotencyKey));
      return page;
    },
    {
      onSuccess: async (page) => {
        await refresh(page.notebook_id);
        setNaming(null);
        openPage(page.item.id);
      },
    },
  );
  const rename = useIdempotentMutation<Item, { id: string; title: string }>(
    ({ id, title }, idempotencyKey) => api.items.update(id, { title }, { idempotencyKey }),
    {
      onSuccess: async (item) => {
        await refresh(item.id);
        setNaming(null);
      },
    },
  );
  const saving = createNotebook.isPending || createPage.isPending || rename.isPending;
  const failed = createNotebook.isError || createPage.isError || rename.isError;

  const submitName = (title: string, tagIds: string[]) => {
    if (naming === null) return;
    if (naming.kind === "notebook") createNotebook.mutate({ title, tagIds });
    else if (naming.kind === "page")
      createPage.mutate({ notebook: naming.notebook.id, title, tagIds });
    else rename.mutate({ id: naming.item.id, title });
  };
  const startNaming = (next: Naming) => {
    createNotebook.reset();
    createPage.reset();
    rename.reset();
    setNaming(next);
  };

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
                startNaming({ kind: "notebook" });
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
                startNaming({ kind: "page", notebook: notebook.item });
              }}
              onRename={() => {
                startNaming({ kind: "rename", item: notebook.item });
              }}
              onDeleted={() => refresh()}
              onOpenPage={openPage}
              onShare={() => {
                // The item details hold members, roles and the V7 preview (T3.2.5).
                openItem("item", notebook.item.id, "people");
              }}
            />
          ))}
        </View>
      )}
      <NameSheet
        visible={naming !== null}
        title={
          naming?.kind === "notebook"
            ? t("notebooks.newNotebook")
            : naming?.kind === "page"
              ? t("notebooks.newPageIn", { notebook: naming.notebook.title })
              : t("notebooks.rename")
        }
        submitLabel={naming?.kind === "rename" ? t("notebooks.save") : t("notebooks.create")}
        initial={naming?.kind === "rename" ? naming.item.title : ""}
        saving={saving}
        failed={failed}
        withTags={naming?.kind === "notebook" || naming?.kind === "page"}
        onClose={() => {
          setNaming(null);
        }}
        onSubmit={submitName}
      />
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
        <Text className="flex-1 font-semibold">{item.title}</Text>
        {notebook.shared ? (
          <View className="rounded-full bg-primary/15 px-2 py-0.5">
            <Text className="text-xs font-semibold text-primary">{t("notebooks.shared")}</Text>
          </View>
        ) : null}
        {notebook.is_default ? (
          <Text tone="muted" className="text-sm">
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
        {notebook.is_default ? null : confirming ? (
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
          {t("notebooks.saveFailed")}
        </Text>
      ) : null}
    </Card>
  );
}
