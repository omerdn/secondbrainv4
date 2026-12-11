/** What "Yeni ekle" creates (PRD UX6, H7): each opens its own creation window. */
export const createKinds = ["task", "routine", "goal"] as const;
export type CreateKind = (typeof createKinds)[number];

export interface ShortcutEvent {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  /** Focus is in a text field, where "N" is a letter. */
  typing: boolean;
}

/** "N" outside a text field opens "Yeni ekle" (design: Sidebar). */
export function isNewShortcut(event: ShortcutEvent): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey || event.typing) return false;
  return event.key === "n" || event.key === "N";
}
