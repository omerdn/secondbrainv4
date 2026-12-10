import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { NotebookSummary } from "@secondbrain/api-types";
import { Button, cx, EmptyState, Icon, IconButton, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, ScrollView, View } from "react-native";

import { type ScreenFrame, ScreenFrameContext } from "@/features/shell";
import { useOpenItem } from "@/lib/detail";
import { isOwnerOnly, useItemPermissions } from "@/lib/items";
import { prefStorage } from "@/lib/device-prefs";
import { TagFilterEmpty, useTagFiltered } from "@/lib/tag-filter";

import { useNotebookNaming } from "./naming";
import { PageScreen } from "./PageScreen";

/** Width of the notebook's own page menu. */
const MENU_WIDTH = 260;

/** Where the last opened notebook and page are remembered on this device. */
const LAST_KEY = "notebooks.last";

/** The remembered notebook and page, read defensively (pure; see tests). */
export function parseLastOpened(raw: string | null): { nb: string; page?: string } | null {
  if (raw === null) return null;
  try {
    const value = JSON.parse(raw) as unknown;
    if (typeof value !== "object" || value === null) return null;
    const { nb, page } = value as { nb?: unknown; page?: unknown };
    if (typeof nb !== "string" || nb === "") return null;
    return typeof page === "string" && page !== "" ? { nb, page } : { nb };
  } catch {
    return null;
  }
}

const workspaceHref = (nb: string, page?: string) => {
  const query = `nb=${encodeURIComponent(nb)}${page === undefined ? "" : `&page=${encodeURIComponent(page)}`}`;
  return `/notebooks?${query}` as Href;
};

/**
 * Notebooks on wide screens (PRD Y1, §6.6, T7.6.13): the app sidebar, then the notebook's own
 * menu (a notebook switcher on top, its pages under it), then the open page. The address carries
 * the notebook and the page; the last ones are remembered on this device. Only notebooks and
 * pages the server lists are ever shown: an id the user cannot see falls back to the default.
 */
export function NotebookWorkspace({
  notebookId,
  pageId,
}: {
  notebookId?: string | undefined;
  pageId?: string | undefined;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const openItem = useOpenItem();
  const notebooks = useQuery({ queryKey: ["notebooks"], queryFn: () => api.notebooks.list() });
  const shown = useTagFiltered(notebooks.data, (notebook) => notebook.item.id);
  const go = (nb: string, page?: string) => {
    router.replace(workspaceHref(nb, page));
  };

  // No notebook in the address: reopen the last one from this device.
  useEffect(() => {
    if (notebookId !== undefined) return;
    let alive = true;
    void prefStorage.load(LAST_KEY).then((raw) => {
      const last = parseLastOpened(raw);
      if (alive && last !== null) router.replace(workspaceHref(last.nb, last.page));
    });
    return () => {
      alive = false;
    };
  }, [notebookId, router]);
  useEffect(() => {
    if (notebookId === undefined) return;
    void prefStorage.save(LAST_KEY, JSON.stringify({ nb: notebookId, page: pageId ?? null }));
  }, [notebookId, pageId]);

  const all = notebooks.data ?? [];
  const current =
    all.find((notebook) => notebook.item.id === notebookId) ??
    all.find((notebook) => notebook.is_default) ??
    all[0];
  const detail = useQuery({
    queryKey: ["notebook", current?.item.id],
    queryFn: () => api.notebooks.get(current?.item.id ?? ""),
    enabled: current !== undefined,
  });
  const pages = detail.data?.pages ?? [];
  // A page outside this notebook's list is not shown (V9): the pane asks to pick one instead.
  const openPage = pages.find((page) => page.item.id === pageId);

  const naming = useNotebookNaming({
    onNotebookCreated: (notebook) => {
      go(notebook.item.id);
    },
    onPageCreated: (page) => {
      go(page.notebook_id, page.item.id);
    },
  });
  const [confirming, setConfirming] = useState(false);
  // V6: only the owner deletes; for anyone else the action is hidden (T7.7.5).
  const canDelete = useItemPermissions(current?.item.id)?.includes("delete") ?? false;
  const remove = useIdempotentMutation<void, string>(
    (id, idempotencyKey) => api.items.trash(id, { idempotencyKey }),
    {
      onSuccess: async () => {
        setConfirming(false);
        await naming.refresh();
        const fallback = all.find((notebook) => notebook.is_default);
        if (fallback !== undefined) go(fallback.item.id);
      },
    },
  );

  // The page pane draws its title here; the page screen is its body (as in a detail modal).
  const [pageTitle, setPageTitle] = useState("");
  const frame = useMemo<ScreenFrame>(
    () => ({ mode: "modal", setTitle: setPageTitle, setItem: () => undefined }),
    [],
  );

  if (notebooks.isPending) {
    return (
      <View className="flex-1 p-8">
        <Text tone="muted">{t("common.loading")}</Text>
      </View>
    );
  }
  if (notebooks.isError || current === undefined) {
    return (
      <View className="flex-1 p-8">
        <EmptyState
          title={t("notebooks.loadFailed")}
          action={{
            title: t("items.detail.retry"),
            onPress: () => {
              void notebooks.refetch();
            },
          }}
        />
      </View>
    );
  }

  const { item } = current;
  return (
    <View className="flex-1 flex-row">
      <View
        testID="notebook-menu"
        accessibilityLabel={t("notebooks.menu")}
        className="border-r border-border bg-surface"
        style={{ width: MENU_WIDTH }}
      >
        <NotebookSwitcher
          notebooks={shown}
          current={current}
          onPick={(id) => {
            setConfirming(false);
            go(id);
          }}
          onNew={() => {
            naming.start({ kind: "notebook" });
          }}
        />
        {all.length > 0 && shown.length === 0 ? (
          <View className="px-3">
            <TagFilterEmpty compact />
          </View>
        ) : null}
        <View className="flex-row flex-wrap items-center gap-1 border-b border-border px-2 pb-2">
          <IconButton
            icon="members"
            size="sm"
            label={t("notebooks.shareOf", { title: item.title })}
            onPress={() => {
              openItem("item", item.id, "people");
            }}
          />
          <IconButton
            icon="settings"
            size="sm"
            label={t("notebooks.settingsOf", { title: item.title })}
            onPress={() => {
              openItem("item", item.id, "settings");
            }}
          />
          <IconButton
            icon="rename"
            size="sm"
            label={t("notebooks.renameOf", { title: item.title })}
            onPress={() => {
              naming.start({ kind: "rename", item });
            }}
          />
          {current.is_default || !canDelete ? null : confirming ? (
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
                size="sm"
                label={t("notebooks.cancel")}
                onPress={() => {
                  setConfirming(false);
                }}
              />
            </>
          ) : (
            <IconButton
              icon="delete"
              size="sm"
              tone="danger"
              label={t("notebooks.deleteOf", { title: item.title })}
              onPress={() => {
                setConfirming(true);
              }}
            />
          )}
        </View>
        {remove.isError ? (
          <Text variant="caption" tone="danger" accessibilityRole="alert" className="px-3 pt-1">
            {isOwnerOnly(remove.error) ? t("notebooks.ownerOnly") : t("notebooks.saveFailed")}
          </Text>
        ) : null}
        <View className="flex-row items-center justify-between px-3 pt-2">
          <Text variant="label" tone="muted">
            {t("notebooks.pages")}
          </Text>
          <IconButton
            icon="pageAdd"
            size="sm"
            tone="primary"
            label={t("notebooks.newPageIn", { notebook: item.title })}
            onPress={() => {
              naming.start({ kind: "page", notebook: item });
            }}
          />
        </View>
        <ScrollView contentContainerClassName="gap-0.5 px-2 pb-4">
          {detail.isPending ? (
            <Text tone="muted" className="px-2">
              {t("common.loading")}
            </Text>
          ) : detail.isError ? (
            <Text tone="danger" className="px-2">
              {t("notebooks.loadFailed")}
            </Text>
          ) : pages.length === 0 ? (
            <Text tone="muted" className="px-2">
              {t("notebooks.noPages")}
            </Text>
          ) : (
            pages.map((page) => {
              const active = page.item.id === openPage?.item.id;
              return (
                <Pressable
                  key={page.item.id}
                  accessibilityRole="link"
                  accessibilityLabel={page.item.title}
                  accessibilityState={{ selected: active }}
                  aria-current={active ? "page" : undefined}
                  onPress={() => {
                    go(item.id, page.item.id);
                  }}
                  className={cx(
                    "flex-row items-center gap-2 rounded-md px-2 py-2 active:opacity-70",
                    active && "bg-surface-raised",
                  )}
                >
                  <Icon icon="page" size={16} tone={active ? "primary" : "muted"} />
                  <Text
                    numberOfLines={1}
                    className={cx("flex-1", active && "font-semibold text-primary")}
                  >
                    {page.item.title}
                  </Text>
                </Pressable>
              );
            })
          )}
        </ScrollView>
      </View>
      <View className="flex-1">
        {openPage === undefined ? (
          <View className="flex-1 justify-center p-8">
            <EmptyState
              title={pages.length === 0 ? t("notebooks.noPages") : t("notebooks.pickPage")}
            />
          </View>
        ) : (
          <ScrollView className="flex-1" contentContainerClassName="gap-4 px-8 pb-8 pt-8">
            <Text variant="title" accessibilityRole="header">
              {pageTitle}
            </Text>
            <ScreenFrameContext.Provider value={frame}>
              <PageScreen
                key={openPage.item.id}
                id={openPage.item.id}
                onDeleted={() => {
                  go(item.id);
                }}
                onMoved={(notebookId) => {
                  go(notebookId, openPage.item.id);
                }}
              />
            </ScreenFrameContext.Provider>
          </ScrollView>
        )}
      </View>
      {naming.sheet}
    </View>
  );
}

/**
 * The selected notebook's name with a drop-down of every notebook (personal, shared, team) and
 * "new notebook". Opens on press; no hover (ADR-0012).
 */
function NotebookSwitcher({
  notebooks,
  current,
  onPick,
  onNew,
}: {
  notebooks: readonly NotebookSummary[];
  current: NotebookSummary;
  onPick: (id: string) => void;
  onNew: () => void;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <View className="gap-1 px-2 py-2">
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={t("notebooks.switcher", { notebook: current.item.title })}
        accessibilityState={{ expanded: open }}
        onPress={() => {
          setOpen(!open);
        }}
        className="min-h-10 flex-row items-center gap-2 rounded-md px-2 active:opacity-70"
      >
        <Icon icon="notebook" size={18} tone="muted" />
        <Text numberOfLines={1} className="flex-1 font-semibold">
          {current.item.title}
        </Text>
        {current.shared ? <SharedBadge /> : null}
        <Icon icon={open ? "collapse" : "expand"} size={16} tone="muted" />
      </Pressable>
      {open ? (
        <View role="menu" className="gap-0.5 rounded-md border border-border bg-background p-1">
          {notebooks.map((notebook) => {
            const selected = notebook.item.id === current.item.id;
            return (
              <Pressable
                key={notebook.item.id}
                accessibilityRole="menuitem"
                accessibilityLabel={notebook.item.title}
                accessibilityState={{ selected }}
                onPress={() => {
                  setOpen(false);
                  onPick(notebook.item.id);
                }}
                className={cx(
                  "min-h-9 flex-row items-center gap-2 rounded px-2 active:opacity-70",
                  selected && "bg-surface-raised",
                )}
              >
                <Text numberOfLines={1} className={cx("flex-1", selected && "font-semibold")}>
                  {notebook.item.title}
                </Text>
                {notebook.shared ? <SharedBadge /> : null}
                {notebook.is_default ? (
                  <Text variant="caption" tone="muted">
                    {t("notebooks.default")}
                  </Text>
                ) : null}
              </Pressable>
            );
          })}
          <Pressable
            accessibilityRole="menuitem"
            accessibilityLabel={t("notebooks.newNotebook")}
            onPress={() => {
              setOpen(false);
              onNew();
            }}
            className="min-h-9 flex-row items-center gap-2 rounded border-t border-border px-2 active:opacity-70"
          >
            <Icon icon="notebookAdd" size={16} tone="primary" />
            <Text className="text-primary">{t("notebooks.newNotebook")}</Text>
          </Pressable>
        </View>
      ) : null}
    </View>
  );
}

function SharedBadge() {
  const { t } = useTranslation();
  return (
    <View className="rounded-full bg-primary/15 px-2 py-0.5">
      <Text className="text-xs font-semibold text-primary">{t("notebooks.shared")}</Text>
    </View>
  );
}
