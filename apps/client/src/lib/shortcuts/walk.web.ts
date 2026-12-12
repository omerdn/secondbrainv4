import { step } from "./match";

const ITEM = "[data-nav-id]";

const focused = (): HTMLElement | null =>
  document.activeElement?.closest<HTMLElement>(ITEM) ?? null;

/** The item in focus, e.g. the task X completes (PRD G3a). */
export function focusedItem(): { kind: string; id: string } | null {
  const { navKind: kind, navId: id } = focused()?.dataset ?? {};
  return kind === undefined || id === undefined ? null : { kind, id };
}

/** Moves the focus to the next (J) or the previous (K) item on the screen. */
export function walkItems(by: 1 | -1): void {
  // Screens left behind by navigation stay in the page, undrawn.
  const items = [...document.querySelectorAll<HTMLElement>(ITEM)].filter(
    (element) => element.getClientRects().length > 0,
  );
  const current = focused();
  const target = items[step(items.length, current === null ? -1 : items.indexOf(current), by)];
  target?.focus();
  target?.scrollIntoView({ block: "nearest" });
}
