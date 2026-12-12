/** The item in focus; native has no keyboard focus to read. */
export function focusedItem(): { kind: string; id: string } | null {
  return null;
}

/** Moves the focus to the next or the previous item on the screen. */
export function walkItems(_by: 1 | -1): void {}
