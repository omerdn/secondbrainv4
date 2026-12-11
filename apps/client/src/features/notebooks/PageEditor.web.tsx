import { CollabEditor } from "@/lib/editor/CollabEditor";
import type { Presence } from "@/lib/editor/collab";

/** Web: the collaborative TipTap editor (T2.5.7, ADR-0019). */
export function PageEditor({
  pageId,
  user,
  readOnly = false,
  onPresence,
  onLinkItem,
}: {
  pageId: string;
  user: { id: string; name: string };
  /** Without EDIT on the page (V3: a linked item's watcher), it opens read-only. */
  readOnly?: boolean;
  onPresence?: (people: Presence[]) => void;
  /** "Nesneye bağla" in the "/" menu; left out without LINK on the page (V4). */
  onLinkItem?: (() => void) | undefined;
}) {
  return (
    <CollabEditor
      pageId={pageId}
      user={user}
      readOnly={readOnly}
      onPresence={onPresence}
      onLinkItem={onLinkItem}
    />
  );
}
