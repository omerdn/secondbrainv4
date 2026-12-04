/** Pure parts of the app-wide tag filter (PRD E5–E7, ADR-0027). */

/** Reads a saved choice; anything unexpected is no choice. */
export function parseSelection(raw: string | null): string[] {
  if (raw === null) return [];
  try {
    const value: unknown = JSON.parse(raw);
    return Array.isArray(value) ? value.filter((id): id is string => typeof id === "string") : [];
  } catch {
    return [];
  }
}

/** The choice without tags that were deleted or are no longer visible (E7). */
export function pruneSelection(selected: readonly string[], visible: readonly string[]): string[] {
  const known = new Set(visible);
  return selected.filter((id) => known.has(id));
}

/**
 * `list` narrowed to the items in `ids`; with no filter (`ids` null) it is `list` itself, so
 * screens can apply it unconditionally.
 */
export function keepTagged<T>(
  list: readonly T[],
  ids: ReadonlySet<string> | null,
  idOf: (entry: T) => string,
): T[] {
  return ids === null ? [...list] : list.filter((entry) => ids.has(idOf(entry)));
}
