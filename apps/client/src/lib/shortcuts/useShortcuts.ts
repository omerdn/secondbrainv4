import type { ShortcutAction } from "./match";

/** What each shortcut does; one left out does nothing. */
export type ShortcutHandlers = Partial<Record<ShortcutAction, (() => void) | undefined>>;

/** Native has no keyboard shortcuts; everything they do is also on the screen (ADR-0012). */
export function useShortcuts(_handlers: ShortcutHandlers): void {}
