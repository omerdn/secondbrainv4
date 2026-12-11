import { View } from "react-native";

import { CollabEditor } from "@/lib/editor/CollabEditor";
import type { Presence } from "@/lib/editor/collab";

/**
 * Mobile: the collaborative page editor in a WebView (T4.2.2, ADR-0019). The page screen
 * scrolls, so the editor gets a fixed height and scrolls inside.
 */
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
    <View style={{ height: 520 }}>
      <CollabEditor
        pageId={pageId}
        user={user}
        readOnly={readOnly}
        onPresence={onPresence}
        onLinkItem={onLinkItem}
      />
    </View>
  );
}
