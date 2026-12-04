import { View } from "react-native";

import { CollabEditor } from "@/lib/editor/CollabEditor";

/**
 * Mobile: the collaborative page editor in a WebView (T4.2.2, ADR-0019). The page screen
 * scrolls, so the editor gets a fixed height and scrolls inside.
 */
export function PageEditor({
  pageId,
  user,
}: {
  pageId: string;
  user: { id: string; name: string };
}) {
  return (
    <View style={{ height: 520 }}>
      <CollabEditor pageId={pageId} user={user} />
    </View>
  );
}
