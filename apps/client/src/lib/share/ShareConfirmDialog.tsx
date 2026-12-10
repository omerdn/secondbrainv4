import { useApi } from "@secondbrain/api-client/react";
import type { AccessPreview, AccessPreviewRequest } from "@secondbrain/api-types";
import { Button, Sheet, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { kindLabel } from "@/lib/items";
import { mergePreviews } from "@/lib/people";

export interface ShareConfirmDialogProps {
  /**
   * The action about to happen, or several that happen together (adding several people at once,
   * UX13): they get one warning and one approval. `null` or an empty list keeps the dialog closed.
   */
  request: AccessPreviewRequest | readonly AccessPreviewRequest[] | null;
  /**
   * Names the caller already knows, by user id. The server does not name the person being added,
   * so the screen that picked them passes the name here.
   */
  knownNames?: Readonly<Record<string, string>>;
  /**
   * Adds what the server cannot see from the separate previews, e.g. that people being invited
   * will also see pages linked in the same step. It may only add to the warning, never remove.
   */
  adjust?: (preview: AccessPreview) => AccessPreview;
  /** Names the action on the confirm button, e.g. "Bağla". */
  confirmLabel: string;
  /** Runs the action. Only reachable once the preview has been shown. */
  onConfirm: () => void;
  onCancel: () => void;
  /** The action is running. */
  busy?: boolean;
  /**
   * Linking a page (V3): the sentence above the people who will see the page but not the linked
   * item, and, for the item's owner, a shortcut that links and then opens the item to add them.
   */
  notSeeing?: { note: string; action?: { label: string; onPress: () => void } };
}

/**
 * Shows who would gain access to what before an action that widens visibility, and asks for
 * approval (PRD V7). The action cannot be confirmed until the server has answered. When nobody
 * would gain access to anything (adding a member to an item with nothing linked, T7.7.4), there
 * is nothing to warn about: the action runs without asking.
 */
export function ShareConfirmDialog({
  request,
  knownNames = {},
  adjust,
  confirmLabel,
  onConfirm,
  onCancel,
  busy = false,
  notSeeing,
}: ShareConfirmDialogProps) {
  const { t } = useTranslation();
  const api = useApi();
  const requests: readonly AccessPreviewRequest[] =
    request === null ? [] : Array.isArray(request) ? request : [request as AccessPreviewRequest];
  const open = requests.length > 0;
  const preview = useQuery({
    queryKey: ["access", "preview", requests],
    queryFn: async () => {
      if (!open) {
        throw new Error("no action to preview");
      }
      const merged = mergePreviews(await Promise.all(requests.map((r) => api.access.preview(r))));
      return adjust === undefined ? merged : adjust(merged);
    },
    enabled: open,
    // Always asks again: who can see an item may have changed since the last time.
    staleTime: 0,
    gcTime: 0,
  });
  // Refetching old data must not count as an answer for the current state.
  const ready = preview.isSuccess && !preview.isFetching;
  // Moving a page out of a shared notebook warns about who loses it, too (Y8).
  // Linking a page also tells who will not see the linked item (V3).
  const nothingToWarn =
    ready &&
    preview.data.items.length === 0 &&
    (preview.data.losing ?? []).length === 0 &&
    (preview.data.not_seeing ?? []).length === 0;
  // Runs the action once per request when there is nothing to warn about. Callers often build
  // the request inline, so it is compared by content, not identity; closing forgets it, so the
  // same action asked for again later runs again.
  const key = open ? JSON.stringify(requests) : null;
  const ran = useRef<string | null>(null);
  useEffect(() => {
    if (key === null) {
      ran.current = null;
    } else if (nothingToWarn && ran.current !== key) {
      ran.current = key;
      onConfirm();
    }
  }, [key, nothingToWarn, onConfirm]);
  return (
    <Sheet
      visible={open && !nothingToWarn}
      onClose={onCancel}
      title={t("share.title")}
      closeLabel={t("share.cancel")}
      footer={
        <View className="flex-row justify-end">
          <Button title={confirmLabel} disabled={!ready} loading={busy} onPress={onConfirm} />
        </View>
      }
    >
      {preview.isError ? (
        <View className="gap-2">
          <Text tone="danger" accessibilityRole="alert">
            {t("share.failed")}
          </Text>
          <View className="self-start">
            <Button
              title={t("share.retry")}
              variant="secondary"
              size="sm"
              onPress={() => {
                void preview.refetch();
              }}
            />
          </View>
        </View>
      ) : !ready ? (
        <Text tone="muted">{t("share.checking")}</Text>
      ) : nothingToWarn ? null : (
        <View className="gap-3">
          {preview.data.items.length > 0 ? (
            <>
              <View className="gap-1">
                <Text>{t("share.people")}</Text>
                {preview.data.people.map((person) => (
                  <Text key={person.id} className="font-semibold">
                    {person.display_name ?? knownNames[person.id] ?? t("share.unknownPerson")}
                  </Text>
                ))}
              </View>
              <View className="gap-1">
                <Text>{t("share.objects", { count: preview.data.items.length })}</Text>
                {preview.data.items.map((item) => (
                  <Text key={item.item_id}>
                    {t("share.object", {
                      kind: t(`items.kinds.${kindLabel(item.kind)}`),
                      title: item.title,
                    })}
                  </Text>
                ))}
              </View>
            </>
          ) : null}
          {(preview.data.losing ?? []).length > 0 ? (
            <View className="gap-1">
              <Text>{t("share.losingPeople")}</Text>
              {(preview.data.losing_people ?? []).map((person) => (
                <Text key={person.id} className="font-semibold">
                  {person.display_name ?? knownNames[person.id] ?? t("share.unknownPerson")}
                </Text>
              ))}
              {(preview.data.losing ?? []).map((item) => (
                <Text key={item.item_id}>
                  {t("share.object", {
                    kind: t(`items.kinds.${kindLabel(item.kind)}`),
                    title: item.title,
                  })}
                </Text>
              ))}
            </View>
          ) : null}
          {(preview.data.not_seeing ?? []).length > 0 ? (
            <View className="gap-1">
              {notSeeing === undefined ? null : <Text>{notSeeing.note}</Text>}
              {(preview.data.not_seeing ?? []).map((person) => (
                <Text key={person.id} className="font-semibold">
                  {person.display_name ?? knownNames[person.id] ?? t("share.unknownPerson")}
                </Text>
              ))}
              {notSeeing?.action === undefined ? null : (
                <View className="self-start">
                  <Button
                    title={notSeeing.action.label}
                    variant="secondary"
                    size="sm"
                    disabled={busy}
                    onPress={notSeeing.action.onPress}
                  />
                </View>
              )}
            </View>
          ) : null}
        </View>
      )}
    </Sheet>
  );
}
