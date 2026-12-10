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
  onPresence,
}: {
  pageId: string;
  user: { id: string; name: string };
  onPresence?: (people: Presence[]) => void;
}) {
  return (
    <View style={{ height: 520 }}>
      <CollabEditor pageId={pageId} user={user} onPresence={onPresence} />
    </View>
  );
}
