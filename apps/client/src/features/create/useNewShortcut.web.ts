import { useEffect, useRef } from "react";

import { isNewShortcut } from "./kinds";

const typingIn = (target: EventTarget | null): boolean => {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement
  );
};

/** Opens "Yeni ekle" on "N" outside a text field and outside open dialogs. */
export function useNewShortcut(open: () => void): void {
  const openRef = useRef(open);
  openRef.current = open;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const inDialog =
        event.target instanceof HTMLElement && event.target.closest('[aria-modal="true"]') !== null;
      if (
        !inDialog &&
        isNewShortcut({
          key: event.key,
          metaKey: event.metaKey,
          ctrlKey: event.ctrlKey,
          altKey: event.altKey,
          typing: typingIn(event.target),
        })
      ) {
        event.preventDefault();
        openRef.current();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
    };
  }, []);
}
