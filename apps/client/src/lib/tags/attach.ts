import type { Endpoints } from "@secondbrain/api-client";
import { useToast } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";

/**
 * Attaches `tagIds` to a freshly created item (PRD E8). Each request gets a key derived from the
 * creation's key, so re-submitting after a failure does not double up. Resolves to the tags
 * that could not be attached; the item itself stays created either way.
 */
export async function attachTags(
  api: Pick<Endpoints, "items">,
  itemId: string,
  tagIds: readonly string[],
  idempotencyKey: string,
): Promise<string[]> {
  const results = await Promise.allSettled(
    tagIds.map((tagId) =>
      api.items.attachTag(itemId, tagId, { idempotencyKey: `${idempotencyKey}-tag-${tagId}` }),
    ),
  );
  return tagIds.filter((_, index) => results[index]?.status === "rejected");
}

/** Tells the user when some chosen tags did not make it onto a new item. */
export function useAttachWarning(): (failed: readonly string[]) => void {
  const { t } = useTranslation();
  const toast = useToast();
  return (failed) => {
    if (failed.length > 0) toast.show({ message: t("tags.attachFailed"), tone: "danger" });
  };
}
