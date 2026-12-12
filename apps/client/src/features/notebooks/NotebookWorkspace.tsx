import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { NotebookSummary } from "@secondbrain/api-types";
import {
  Button,
  EmptyState,
  Icon,
  IconButton,
  type IconMeaning,
  Input,
  Menu,
  StatePressable,
  Text,
  themes,
  useEffects,
  useMenu,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ScrollView, View } from "react-native";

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

  const c = themes[useScheme()];
  const fx = useEffects();
  const menu = useMenu();
  const [query, setQuery] = useState("");
  const needle = query.trim().toLocaleLowerCase("tr");
  const listed = pages.filter((page) => page.item.title.toLocaleLowerCase("tr").includes(needle));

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
        style={{
          width: MENU_WIDTH,
          // Icon hints reach over the page pane.
          zIndex: 1,
          paddingHorizontal: 12,
          paddingVertical: 16,
          gap: 16,
          backgroundColor: c["surface-hover"],
          borderRightWidth: 1,
          borderColor: c.border,
        }}
      >
        <NotebookSwitcher
          notebooks={shown}
          current={current}
          onPick={(id) => {
            setConfirming(false);
            setQuery("");
            go(id);
          }}
          onNew={() => {
            naming.start({ kind: "notebook" });
          }}
        />
        {all.length > 0 && shown.length === 0 ? <TagFilterEmpty compact /> : null}
        <Input
          label={t("notebooks.searchPages")}
          hideLabel
          placeholder={t("notebooks.searchPages")}
          value={query}
          onChangeText={setQuery}
        />
        <View className="flex-1" style={{ gap: 2 }}>
          <View className="flex-row items-center justify-between" style={{ paddingLeft: 10 }}>
            <Text variant="eyebrow" tone="muted">
              {t("notebooks.pages")}
            </Text>
            <IconButton
              icon="add"
              size="sm"
              label={t("notebooks.newPageIn", { notebook: item.title })}
              onPress={() => {
                naming.start({ kind: "page", notebook: item });
              }}
            />
          </View>
          <ScrollView className="flex-1" contentContainerStyle={{ gap: 2, paddingBottom: 8 }}>
            {detail.isPending ? (
              <MenuNote text={t("common.loading")} />
            ) : detail.isError ? (
              <MenuNote text={t("notebooks.loadFailed")} danger />
            ) : pages.length === 0 ? (
              <MenuNote text={t("notebooks.noPages")} />
            ) : listed.length === 0 ? (
              <MenuNote text={t("notebooks.noPageMatch")} />
            ) : (
              listed.map((page) => {
                const active = page.item.id === openPage?.item.id;
                return (
                  <StatePressable
                    key={page.item.id}
                    accessibilityRole="link"
                    accessibilityLabel={page.item.title}
                    accessibilityState={{ selected: active }}
                    aria-current={active ? "page" : undefined}
                    onPress={() => {
                      go(item.id, page.item.id);
                    }}
                    className="flex-row items-center"
                    style={({ hovered }) => ({
                      minHeight: 38,
                      gap: 10,
                      paddingHorizontal: 10,
                      borderRadius: 10,
                      backgroundColor: active
                        ? c.surface
                        : hovered
                          ? c["surface-2"]
                          : "transparent",
                      boxShadow: active ? fx.shadowActiveNav : undefined,
                      ...webTransition(),
                    })}
                  >
                    <Icon icon="page" size={16} tone={active ? "primary" : "muted"} />
                    <Text
                      variant="small"
                      weight={active ? 600 : 400}
                      numberOfLines={1}
                      className="flex-1"
                    >
                      {page.item.title}
                    </Text>
                  </StatePressable>
                );
              })
            )}
          </ScrollView>
        </View>
        {remove.isError ? (
          <Text variant="meta" tone="danger" accessibilityRole="alert">
            {isOwnerOnly(remove.error) ? t("notebooks.ownerOnly") : t("notebooks.saveFailed")}
          </Text>
        ) : null}
        <View
          className="flex-row items-center"
          style={{ gap: 4, borderTopWidth: 1, borderColor: c.border, paddingTop: 12 }}
        >
          {confirming ? (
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
            <>
              <FootButton
                icon="members"
                title={t("notebooks.membersShort")}
                label={t("notebooks.shareOf", { title: item.title })}
                onPress={() => {
                  openItem("item", item.id, "people");
                }}
              />
              <FootButton
                icon="settings"
                title={t("notebooks.settingsShort")}
                label={t("notebooks.settingsOf", { title: item.title })}
                onPress={() => {
                  openItem("item", item.id, "settings");
                }}
              />
              <View ref={menu.anchorRef} collapsable={false}>
                <IconButton icon="more" label={t("notebooks.more")} onPress={menu.show} />
              </View>
            </>
          )}
        </View>
        <Menu
          visible={menu.open}
          onClose={menu.hide}
          anchorRef={menu.anchorRef}
          label={t("notebooks.more")}
          entries={[
            {
              label: t("notebooks.renameOf", { title: item.title }),
              icon: <Icon icon="rename" size={16} />,
              onPress: () => {
                naming.start({ kind: "rename", item });
              },
            },
            ...(current.is_default || !canDelete
              ? []
              : [
                  {
                    label: t("notebooks.deleteOf", { title: item.title }),
                    icon: <Icon icon="delete" size={16} tone="danger" />,
                    danger: true,
                    onPress: () => {
                      setConfirming(true);
                    },
                  },
                ]),
          ]}
        />
      </View>
      <View className="flex-1" style={{ backgroundColor: c.surface }}>
        {openPage === undefined ? (
          <View className="flex-1 justify-center p-8">
            <EmptyState
              title={pages.length === 0 ? t("notebooks.noPages") : t("notebooks.pickPage")}
              action={{
                title: t("notebooks.newPage"),
                onPress: () => {
                  naming.start({ kind: "page", notebook: item });
                },
              }}
            />
          </View>
        ) : (
          <PageScreen
            key={openPage.item.id}
            id={openPage.item.id}
            notebook={item.title}
            onDeleted={() => {
              go(item.id);
            }}
            onMoved={(next) => {
              go(next, openPage.item.id);
            }}
          />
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
  const c = themes[useScheme()];
  const [open, setOpen] = useState(false);
  return (
    <View style={{ gap: 4 }}>
      <StatePressable
        accessibilityRole="button"
        accessibilityLabel={t("notebooks.switcher", { notebook: current.item.title })}
        accessibilityState={{ expanded: open }}
        onPress={() => {
          setOpen(!open);
        }}
        className="flex-row items-center"
        style={({ hovered }) => ({
          minHeight: 48,
          gap: 10,
          paddingHorizontal: 10,
          borderRadius: 12,
          backgroundColor: hovered ? c["segmented-bg"] : "transparent",
          ...webTransition(),
        })}
      >
        <View
          className="items-center justify-center"
          style={{ width: 32, height: 32, borderRadius: 9, backgroundColor: c["primary-soft"] }}
        >
          <Icon icon="notebook" size={17} strokeWidth={2} tone="primary" />
        </View>
        <View className="flex-1">
          <Text weight={700} numberOfLines={1} style={{ lineHeight: 19 }}>
            {current.item.title}
          </Text>
          <Text
            variant="meta"
            tone="muted"
            numberOfLines={1}
            style={{ fontSize: 12, lineHeight: 15 }}
          >
            {t(current.shared ? "notebooks.sharedNotebook" : "notebooks.personal")}
          </Text>
        </View>
        <Icon icon="sort" size={16} strokeWidth={2} />
      </StatePressable>
      {open ? (
        <View
          role="menu"
          style={{
            gap: 2,
            padding: 6,
            borderRadius: 14,
            borderWidth: 1,
            borderColor: c.border,
            backgroundColor: c.surface,
          }}
        >
          {notebooks.map((notebook) => {
            const selected = notebook.item.id === current.item.id;
            return (
              <StatePressable
                key={notebook.item.id}
                accessibilityRole="menuitem"
                accessibilityLabel={notebook.item.title}
                accessibilityState={{ selected }}
                onPress={() => {
                  setOpen(false);
                  onPick(notebook.item.id);
                }}
                className="flex-row items-center"
                style={({ hovered }) => ({
                  minHeight: 36,
                  gap: 8,
                  paddingHorizontal: 10,
                  borderRadius: 8,
                  backgroundColor: selected
                    ? c["primary-soft"]
                    : hovered
                      ? c["surface-2"]
                      : "transparent",
                  ...webTransition(),
                })}
              >
                <Text
                  variant="small"
                  numberOfLines={1}
                  weight={selected ? 600 : 400}
                  className="flex-1"
                >
                  {notebook.item.title}
                </Text>
                {notebook.shared ? <SharedBadge /> : null}
                {notebook.is_default ? (
                  <Text variant="meta" tone="muted">
                    {t("notebooks.default")}
                  </Text>
                ) : null}
              </StatePressable>
            );
          })}
          <View
            aria-hidden
            style={{
              height: 1,
              marginVertical: 4,
              marginHorizontal: 6,
              backgroundColor: c.divider,
            }}
          />
          <StatePressable
            accessibilityRole="menuitem"
            accessibilityLabel={t("notebooks.newNotebook")}
            onPress={() => {
              setOpen(false);
              onNew();
            }}
            className="flex-row items-center"
            style={({ hovered }) => ({
              minHeight: 36,
              gap: 8,
              paddingHorizontal: 10,
              borderRadius: 8,
              backgroundColor: hovered ? c["surface-2"] : "transparent",
              ...webTransition(),
            })}
          >
            <Icon icon="notebookAdd" size={16} tone="primary" />
            <Text variant="small" weight={600} tone="inherit" style={{ color: c["primary-ink"] }}>
              {t("notebooks.newNotebook")}
            </Text>
          </StatePressable>
        </View>
      ) : null}
    </View>
  );
}

/** One of the two actions at the foot of the menu: people and settings. */
function FootButton({
  icon,
  title,
  label,
  onPress,
}: {
  icon: IconMeaning;
  title: string;
  label: string;
  onPress: () => void;
}) {
  const c = themes[useScheme()];
  return (
    <StatePressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      className="flex-1 flex-row items-center justify-center"
      style={({ hovered }) => ({
        height: 40,
        gap: 6,
        borderRadius: 10,
        backgroundColor: hovered ? c["segmented-bg"] : "transparent",
        ...webTransition(),
      })}
    >
      <Icon icon={icon} size={15} strokeWidth={2} color={c["ink-2"]} />
      <Text variant="meta" weight={600} tone="inherit" style={{ color: c["ink-2"] }}>
        {title}
      </Text>
    </StatePressable>
  );
}

function MenuNote({ text, danger = false }: { text: string; danger?: boolean }) {
  return (
    <Text variant="small" tone={danger ? "danger" : "muted"} style={{ paddingHorizontal: 10 }}>
      {text}
    </Text>
  );
}

function SharedBadge() {
  const { t } = useTranslation();
  return (
    <View className="rounded-full bg-primary-soft px-2 py-0.5">
      <Text variant="meta" weight={600} className="text-primary-ink">
        {t("notebooks.shared")}
      </Text>
    </View>
  );
}
