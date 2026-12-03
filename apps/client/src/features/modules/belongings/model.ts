import type { Belonging } from "@secondbrain/api-types";

/** Query key of the belongings list. */
export const BELONGINGS_KEY = ["belongings"] as const;

/** The longest place (server: `MAX_PLACE`). */
export const MAX_PLACE = 200;

/** Belongings grouped by place, in the server's order (by place, then name). */
export function byPlace(
  belongings: readonly Belonging[],
): { place: string; things: Belonging[] }[] {
  const groups: { place: string; things: Belonging[] }[] = [];
  for (const belonging of belongings) {
    const last = groups.at(-1);
    if (last !== undefined && last.place.toLowerCase() === belonging.place.toLowerCase()) {
      last.things.push(belonging);
    } else {
      groups.push({ place: belonging.place, things: [belonging] });
    }
  }
  return groups;
}

/** The belongings whose name or place contains `query`, ignoring case. */
export function matching(
  belongings: readonly Belonging[],
  query: string,
  locale: string,
): Belonging[] {
  const needle = query.trim().toLocaleLowerCase(locale);
  if (needle === "") return [...belongings];
  return belongings.filter(
    (b) =>
      b.item.title.toLocaleLowerCase(locale).includes(needle) ||
      b.place.toLocaleLowerCase(locale).includes(needle),
  );
}

/** The distinct places already used, for quick picking. */
export function places(belongings: readonly Belonging[]): string[] {
  const seen = new Map<string, string>();
  for (const b of belongings) {
    const key = b.place.toLowerCase();
    if (b.place !== "" && !seen.has(key)) seen.set(key, b.place);
  }
  return [...seen.values()];
}

/** A place to save, or what is wrong with it. */
export function parsePlace(raw: string): { place: string } | { error: "required" | "long" } {
  const place = raw.trim();
  if (place === "") return { error: "required" };
  if ([...place].length > MAX_PLACE) return { error: "long" };
  return { place };
}
