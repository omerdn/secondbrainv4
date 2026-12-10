import { CollabEditor } from "@/lib/editor/CollabEditor";
import type { Presence } from "@/lib/editor/collab";

/** Web: the collaborative TipTap editor (T2.5.7, ADR-0019). */
export function PageEditor({
  pageId,
  user,
  onPresence,
}: {
  pageId: string;
  user: { id: string; name: string };
  onPresence?: (people: Presence[]) => void;
}) {
  return <CollabEditor pageId={pageId} user={user} onPresence={onPresence} />;
}
