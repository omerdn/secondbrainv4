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

/** Most tags the search box suggests at once (E6, T7.6.10). */
export const TAG_SUGGESTION_LIMIT = 8;

/**
 * Tags the search box suggests for `text` (pure; see tests). A leading `#` asks for tags only;
 * without it, tags are suggested above the item results. Matching ignores case the Turkish way;
 * already chosen tags are left out. `tags` holds only tags the user can see (E2, E3).
 */
export function suggestTags<T extends { id: string; name: string }>(
  tags: readonly T[],
  text: string,
  chosen: readonly string[],
): { tagsOnly: boolean; matches: T[] } {
  const trimmed = text.trim();
  const tagsOnly = trimmed.startsWith("#");
  const needle = (tagsOnly ? trimmed.slice(1) : trimmed).trim().toLocaleLowerCase("tr");
  if (needle === "" && !tagsOnly) return { tagsOnly, matches: [] };
  const matches = tags
    .filter((tag) => !chosen.includes(tag.id))
    .filter((tag) => tag.name.toLocaleLowerCase("tr").includes(needle))
    .slice(0, TAG_SUGGESTION_LIMIT);
  return { tagsOnly, matches };
}
