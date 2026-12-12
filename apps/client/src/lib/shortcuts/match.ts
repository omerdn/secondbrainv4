/**
 * The app's keyboard shortcuts (T7.8.16, PRD G3a, H7): which action a key press means. Pure; the
 * web hook reads the event, native has no shortcuts and reaches everything by touch (ADR-0012).
 */
export type ShortcutAction =
  /** ⌘K / Ctrl+K anywhere, "/" outside text: the command palette. */
  | "search"
  /** N: quick add or "Yeni görev" (H7). */
  | "new"
  /** R: "Yeni rutin". */
  | "routine"
  /** O: work session. */
  | "session"
  /** ⇧T: between Gündüz and Akşam. */
  | "theme"
  /** J and K: to the next and the previous item on the screen. */
  | "next"
  | "previous"
  /** X: completes every subtask of the focused task (G3a). */
  | "complete"
  /** ⌘↵ / Ctrl+Enter in a window: goes on, or finishes. */
  | "submit";

export interface ShortcutEvent {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  /** The key is held down: only the first press counts, except while walking a list. */
  repeat: boolean;
  /** Focus is in a field that takes text, where letters are letters. */
  typing: boolean;
  /** A window, panel or menu is open over the page. */
  covered: boolean;
}

const letters: Record<string, ShortcutAction> = {
  n: "new",
  r: "routine",
  o: "session",
  j: "next",
  k: "previous",
  x: "complete",
};

export function matchShortcut(event: ShortcutEvent): ShortcutAction | null {
  if (event.altKey) return null;
  const key = event.key.toLowerCase();
  if (event.metaKey || event.ctrlKey) {
    if (event.repeat) return null;
    if (key === "k") return "search";
    return key === "enter" ? "submit" : null;
  }
  if (event.typing) return null;
  if (key === "/") return event.repeat ? null : "search";
  if (event.covered) return null;
  if (event.shiftKey) return key === "t" && !event.repeat ? "theme" : null;
  const action = letters[key] ?? null;
  if (event.repeat && action !== "next" && action !== "previous") return null;
  return action;
}

/** Where J (`1`) and K (`-1`) go in a list of `count`; from nowhere, to its start or its end. */
export function step(count: number, current: number, by: 1 | -1): number {
  if (count === 0) return -1;
  if (current < 0) return by === 1 ? 0 : count - 1;
  return Math.min(count - 1, Math.max(0, current + by));
}
