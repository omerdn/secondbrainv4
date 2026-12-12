import { useEffect, useRef } from "react";

import { matchShortcut, type ShortcutAction } from "./match";

/** What each shortcut does; one left out does nothing. */
export type ShortcutHandlers = Partial<Record<ShortcutAction, (() => void) | undefined>>;

const typingIn = (target: EventTarget | null): boolean =>
  target instanceof HTMLElement &&
  (target.isContentEditable ||
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement);

/** Windows, panels and menus; what is behind them should not react to keys. */
const COVERS = '[aria-modal="true"], [role="menu"], [role="listbox"]';

/** Listens for the app's shortcuts while mounted (T7.8.16). */
export function useShortcuts(handlers: ShortcutHandlers): void {
  const latest = useRef(handlers);
  latest.current = handlers;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const held = event.metaKey || event.ctrlKey;
      // Text fields keep their key events to themselves (react-native-web), so the combinations
      // that work while typing are read on the way down; plain keys on the way up.
      if (held !== (event.eventPhase === Event.CAPTURING_PHASE)) return;
      // Something closer to the key (an editor, a list) already used it.
      if (event.defaultPrevented || event.isComposing) return;
      const action = matchShortcut({
        key: event.key,
        metaKey: event.metaKey,
        ctrlKey: event.ctrlKey,
        altKey: event.altKey,
        shiftKey: event.shiftKey,
        repeat: event.repeat,
        typing: typingIn(event.target),
        covered: document.querySelector(COVERS) !== null,
      });
      const run = action === null ? undefined : latest.current[action];
      if (run === undefined) return;
      event.preventDefault();
      // So that a button in focus does not also take the Enter of ⌘↵.
      if (held) event.stopPropagation();
      run();
    };
    document.addEventListener("keydown", onKey, true);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      document.removeEventListener("keydown", onKey);
    };
  }, []);
}
