/** Pure helpers for the person's own tag order (PRD E5a, T7.6.12). */

/** `ids` with the entry at `from` moved to `to`; out-of-range moves leave the list as is. */
export function moveTag(ids: readonly string[], from: number, to: number): string[] {
  const next = [...ids];
  if (from < 0 || from >= ids.length || to < 0 || to >= ids.length || from === to) return next;
  const [moved] = next.splice(from, 1);
  if (moved !== undefined) next.splice(to, 0, moved);
  return next;
}

/**
 * Where a row dragged from `from` by `dy` pixels lands, given the height of one row: it takes
 * the slot its middle is over, kept inside the list.
 */
export function dropIndex(from: number, dy: number, rowHeight: number, count: number): number {
  if (count <= 0) return 0;
  const step = rowHeight > 0 ? Math.round(dy / rowHeight) : 0;
  return Math.min(count - 1, Math.max(0, from + step));
}
