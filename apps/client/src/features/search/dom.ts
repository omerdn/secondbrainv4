/** Native has no tabs: the item opens here. */
export function openInNewTab(_kind: string, _id: string): boolean {
  return false;
}

/** Scrolls a row into view; the arrows that need it exist only on the web. */
export function reveal(_id: string): void {}
