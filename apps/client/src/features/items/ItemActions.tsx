import { useApi } from "@secondbrain/api-client/react";
import { IconButton, Sheet, SplitLayout } from "@secondbrain/ui";
import { type UseQueryResult, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useSession } from "@/features/auth";
import { SaveAsTemplate } from "@/features/templates";
import { type DetailPanel, useDetail, useOpenItem } from "@/lib/detail";
import { ItemDetail, type Loadable, roleLabels } from "@/lib/items";
import { TagPicker } from "@/lib/tags";

import { MembersSection } from "./MembersSection";
import { VisibilitySection } from "./VisibilitySection";

function loadable<T, V>(query: UseQueryResult<T>, select: (data: T) => V): Loadable<V> {
  if (query.isSuccess) {
    return { status: "ready", value: select(query.data) };
  }
  if (query.isError) {
    return {
      status: "error",
      retry: () => {
        void query.refetch();
      },
    };
  }
  return { status: "loading" };
}

/**
 * The people and settings icons of an item's detail (PRD UX1, T7.6.6). The person icon holds
 * members, invitations and team visibility (with its widening warnings, ilke 3); the gear holds
 * the owner, roles, tags, links and saving as a template. Each opens its own panel; no hover.
 */
export function ItemActions({ id }: { id: string }) {
  const { t } = useTranslation();
  const api = useApi();
  const { state } = useSession();
  // A detail opened by "share" starts with the people panel open.
  const { panel: initial, current } = useDetail();
  // The task, routine, goal and tracker details show tags and links under the tags box, so the
  // gear keeps only what is left (UX5, UX12); the shared detail still has them here.
  const ownBoxes = current !== null && current.kind !== "item";
  const [panel, setPanel] = useState<DetailPanel | null>(initial);
  const item = useQuery({ queryKey: ["item", id], queryFn: () => api.items.get(id) });
  const members = useQuery({
    queryKey: ["item", id, "members"],
    queryFn: () => api.items.members(id),
    enabled: item.isSuccess,
  });
  // Members besides the owner; the owner alone is not worth a badge.
  const others = members.data === undefined ? 0 : Math.max(0, members.data.members.length - 1);
  if (!item.isSuccess) return null;
  const close = () => {
    setPanel(null);
  };
  const settingsLabel = ownBoxes ? t("items.actions.settingsOnly") : t("items.actions.settings");
  const peopleLabel =
    others > 0 ? t("items.actions.peopleCount", { count: others }) : t("items.actions.people");
  return (
    <View className="flex-row items-center gap-1">
      <IconButton
        icon="members"
        label={peopleLabel}
        badge={others}
        selected={panel === "people"}
        onPress={() => {
          setPanel("people");
        }}
      />
      <IconButton
        icon="settings"
        label={settingsLabel}
        selected={panel === "settings"}
        onPress={() => {
          setPanel("settings");
        }}
      />
      <Sheet
        visible={panel === "people"}
        onClose={close}
        title={t("items.actions.people")}
        closeLabel={t("tags.close")}
      >
        <View className="gap-6">
          <ItemPeople id={id} me={state.status === "signedIn" ? state.user.id : null} />
        </View>
      </Sheet>
      <Sheet
        visible={panel === "settings"}
        onClose={close}
        title={settingsLabel}
        closeLabel={t("tags.close")}
      >
        <ItemSettings
          id={id}
          me={state.status === "signedIn" ? state.user.id : null}
          ownBoxes={ownBoxes}
        />
      </Sheet>
    </View>
  );
}

function ItemPeople({ id, me }: { id: string; me: string | null }) {
  const api = useApi();
  const item = useQuery({ queryKey: ["item", id], queryFn: () => api.items.get(id) });
  const access = useQuery({
    queryKey: ["item", id, "access"],
    queryFn: () => api.access.explanation(id),
    enabled: item.isSuccess,
  });
  if (!item.isSuccess) return null;
  return (
    <>
      <VisibilitySection
        item={item.data}
        canManage={access.data?.permissions.includes("manage") ?? false}
      />
      <MembersSection item={item.data} me={me} />
    </>
  );
}

/**
 * Owner, roles, why-I-see-this and save-as-template of an item, with its tags and links unless
 * its detail already shows them (UX5, UX12).
 */
export function ItemSettings({
  id,
  me,
  ownBoxes = false,
}: {
  id: string;
  me: string | null;
  /** The detail shows tags and links in its own boxes (UX12). */
  ownBoxes?: boolean;
}) {
  const api = useApi();
  const openItem = useOpenItem();
  const [picking, setPicking] = useState(false);
  const item = useQuery({ queryKey: ["item", id], queryFn: () => api.items.get(id) });
  const enabled = item.isSuccess;
  const access = useQuery({
    queryKey: ["item", id, "access"],
    queryFn: () => api.access.explanation(id),
    enabled,
  });
  const tags = useQuery({
    queryKey: ["item", id, "tags"],
    queryFn: () => api.items.tags(id),
    enabled: enabled && !ownBoxes,
  });
  const links = useQuery({
    queryKey: ["item", id, "links"],
    queryFn: () => api.items.links(id),
    enabled,
  });
  // The owner's name comes with the members, which anyone who sees the item may list (T7.7.5).
  const members = useQuery({
    queryKey: ["item", id, "members"],
    queryFn: () => api.items.members(id),
    enabled,
  });
  if (!item.isSuccess) return null;
  const ownedByMe = item.data.owner.type === "user" && item.data.owner.user_id === me;
  const ownerName = members.data?.members.find((m) => m.roles.includes("owner"))?.display_name;
  return (
    <View className="gap-6">
      <SplitLayout
        main={
          <ItemDetail
            item={item.data}
            ownedByMe={ownedByMe}
            {...(ownerName !== undefined ? { ownerName } : {})}
            roles={loadable(access, (data) => roleLabels(data.reasons))}
            explanation={loadable(access, (data) => data)}
            {...(ownBoxes ? {} : { tags: loadable(tags, (data) => data) })}
            links={loadable(links, (data) => data)}
            listLinks={!ownBoxes}
            onOpenItem={(target) => {
              openItem("item", target);
            }}
            onEditTags={
              !ownBoxes && item.data.deleted_at === null
                ? () => {
                    setPicking(true);
                  }
                : undefined
            }
          />
        }
        aside={
          <SaveAsTemplate
            item={item.data}
            canEdit={access.data?.permissions.includes("edit") ?? false}
          />
        }
      />
      <TagPicker
        itemId={id}
        visible={picking}
        onClose={() => {
          setPicking(false);
        }}
      />
    </View>
  );
}
