import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import type { AccessPreviewRequest, Item, ItemLink } from "@secondbrain/api-types";
import { Icon, IconButton, Input, Sheet, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pressable, View } from "react-native";

import { itemPath, kindLabel } from "@/lib/items";
import { ShareConfirmDialog } from "@/lib/share";

import { PAGE_TARGET_KINDS, pageLinkCandidates } from "./model";

/** The icon of each kind a page can link to. */
function iconOf(kind: string): (typeof PAGE_TARGET_KINDS)[number] {
  return (PAGE_TARGET_KINDS as readonly string[]).includes(kind)
    ? (kind as (typeof PAGE_TARGET_KINDS)[number])
    : "task";
}

/**
 * The items a page is linked to (PRD B1), as small chips in the page's top bar (Y9); only the
 * ones the viewer can see are listed (V9). Linking widens who sees the page (V2), so it is only
 * offered with LINK on the page (V4) and the people who would gain access are shown before it
 * happens (V7). The linked item is not opened to the page's other viewers (V3): the dialog says
 * who will not see it and, when the person linking owns the item, offers to add them to it.
 * Editors without LINK are told that only the owner links.
 */
export function PageLinks({
  pageId,
  picking,
  onPicking,
}: {
  pageId: string;
  /** The picker is also opened from the editor's "/" menu, so the page holds its state. */
  picking: boolean;
  onPicking: (open: boolean) => void;
}) {
  const { t } = useTranslation();
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const [query, setQuery] = useState("");
  const [target, setTarget] = useState<Item | null>(null);
  const [ownerOnly, setOwnerOnly] = useState(false);
  // The item to open once the link is made ("Göreve ekle", V3).
  const openAfter = useRef<Item | null>(null);
  const links = useQuery({
    queryKey: ["links", pageId],
    queryFn: () => api.items.links(pageId),
  });
  const access = useQuery({
    queryKey: ["access", "explanation", pageId],
    queryFn: () => api.access.explanation(pageId),
  });
  const canLink = access.data?.permissions.includes("link") === true;
  const canEdit = access.data?.permissions.includes("edit") === true;
  const targetAccess = useQuery({
    queryKey: ["access", "explanation", target?.id],
    queryFn: () => api.access.explanation(target?.id ?? ""),
    enabled: target !== null,
  });
  // Adding members to the item needs SHARE on it (V5).
  const canAddToTarget = targetAccess.data?.permissions.includes("share") === true;
  const candidates = useQuery({
    queryKey: ["items", "filter", "page-link-targets"],
    queryFn: () => api.items.filter({ kinds: [...PAGE_TARGET_KINDS] }, { limit: 200 }),
    enabled: picking,
  });
  const refresh = () => client.invalidateQueries({ queryKey: ["links", pageId] });
  const link = useIdempotentMutation<ItemLink, string>(
    (targetId, idempotencyKey) => api.items.link(pageId, targetId, { idempotencyKey }),
    {
      onSuccess: async () => {
        await refresh();
        setTarget(null);
        onPicking(false);
        setQuery("");
        const next = openAfter.current;
        openAfter.current = null;
        if (next !== null) {
          const href = itemPath(next.kind, next.id) as Href;
          router.push(href);
        }
      },
    },
  );
  const unlink = useIdempotentMutation<void, string>(
    (targetId, idempotencyKey) => api.items.unlink(pageId, targetId, { idempotencyKey }),
    { onSuccess: refresh },
  );
  const outgoing = (links.data ?? []).filter((l) => l.direction === "outgoing");
  const linked = new Set(outgoing.map((l) => l.item.id));
  const request: AccessPreviewRequest | null =
    target === null ? null : { action: "link", page_id: pageId, item_id: target.id };

  return (
    <>
      {outgoing.map((l) => (
        <View
          key={l.item.id}
          className="flex-row items-center gap-1 rounded-full border border-border bg-surface py-0.5 pl-2 pr-1"
        >
          <Pressable
            accessibilityRole="link"
            accessibilityLabel={t("notebooks.links.open", {
              kind: t(`items.kinds.${kindLabel(l.item.kind)}`),
              title: l.item.title,
            })}
            onPress={() => {
              const href = itemPath(l.item.kind, l.item.id) as Href;
              router.push(href);
            }}
            className="flex-row items-center gap-1 active:opacity-70"
          >
            <Icon icon={iconOf(l.item.kind)} size={14} tone="muted" />
            <Text variant="caption" numberOfLines={1} className="max-w-40">
              {l.item.title}
            </Text>
          </Pressable>
          {canLink ? (
            <IconButton
              icon="close"
              size="sm"
              label={t("notebooks.links.removeOf", { title: l.item.title })}
              onPress={() => {
                unlink.mutate(l.item.id);
              }}
            />
          ) : null}
        </View>
      ))}
      {canLink ? (
        <IconButton
          icon="link"
          size="sm"
          variant="labeled"
          label={t("notebooks.links.add")}
          onPress={() => {
            onPicking(true);
          }}
        />
      ) : canEdit ? (
        // V4: an editor sees why linking is not offered.
        <IconButton
          icon="link"
          size="sm"
          variant="labeled"
          label={t("notebooks.links.add")}
          onPress={() => {
            setOwnerOnly((shown) => !shown);
          }}
        />
      ) : null}
      {ownerOnly && !canLink ? (
        <Text variant="caption" tone="muted" accessibilityRole="alert">
          {t("notebooks.links.ownerOnly")}
        </Text>
      ) : null}
      {link.isError || unlink.isError ? (
        <Text variant="caption" tone="danger" accessibilityRole="alert">
          {t("notebooks.saveFailed")}
        </Text>
      ) : null}
      <Sheet
        visible={picking && target === null}
        onClose={() => {
          onPicking(false);
        }}
        title={t("notebooks.links.pick")}
        closeLabel={t("tags.close")}
      >
        <View className="gap-2">
          <Input label={t("notebooks.links.search")} value={query} onChangeText={setQuery} />
          {candidates.isPending ? (
            <Text tone="muted">{t("common.loading")}</Text>
          ) : (
            pageLinkCandidates(candidates.data?.items ?? [], linked, query).map((item) => {
              // UX2: the kind is shown, so a task and a goal with the same name can be told apart.
              const kind = t(`items.kinds.${kindLabel(item.kind)}`);
              return (
                <Pressable
                  key={item.id}
                  accessibilityRole="button"
                  accessibilityLabel={t("notebooks.links.linkToKind", { kind, title: item.title })}
                  onPress={() => {
                    link.reset();
                    setTarget(item);
                  }}
                  className="flex-row items-center gap-2 rounded-md px-2 py-1.5 active:opacity-70"
                >
                  <Icon icon={iconOf(item.kind)} size={18} tone="muted" />
                  <Text className="flex-1">{item.title}</Text>
                  <Text variant="caption" tone="muted">
                    {kind}
                  </Text>
                </Pressable>
              );
            })
          )}
        </View>
      </Sheet>
      <ShareConfirmDialog
        request={request}
        confirmLabel={t("notebooks.links.confirm")}
        busy={link.isPending}
        onConfirm={() => {
          if (target !== null) link.mutate(target.id);
        }}
        onCancel={() => {
          openAfter.current = null;
          setTarget(null);
        }}
        notSeeing={
          target === null
            ? undefined
            : {
                note: t("notebooks.links.notSeeing", {
                  kind: t(`items.kinds.${kindLabel(target.kind)}`),
                  title: target.title,
                }),
                action: canAddToTarget
                  ? {
                      label: t(`notebooks.links.addTo.${iconOf(target.kind)}`),
                      onPress: () => {
                        openAfter.current = target;
                        link.mutate(target.id);
                      },
                    }
                  : undefined,
              }
        }
      />
    </>
  );
}
