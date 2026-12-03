import type { TrackerSummary, TrackerPersonValue } from "@secondbrain/api-types";

/**
 * Progress modules (series, books; PRD M3, AK5): an item counted up to a total of parts
 * (episodes, pages, lessons), each person's entry the furthest part they reached. A "single"
 * kind (a film) has one part: done or not.
 */
export type ProgressError = "required" | "total";

/** A new item's name and total (none for a single-part kind), or what is wrong with them. */
export function parseProgressItem(
  name: string,
  single: boolean,
  total: string,
  max: number,
): { name: string; total: number | undefined } | { field: "name" | "total"; error: ProgressError } {
  const trimmed = name.trim();
  if (trimmed === "") return { field: "name", error: "required" };
  if (single) return { name: trimmed, total: undefined };
  const raw = total.trim();
  const count = Number(raw);
  if (!/^\d+$/.test(raw) || count < 1 || count > max) {
    return { field: "total", error: "total" };
  }
  return { name: trimmed, total: count };
}

/** The furthest part `me` reached, 0 when none. */
export function myPart(people: readonly TrackerPersonValue[], me: string | null): number {
  return Number(people.find((person) => person.user_id === me)?.value ?? 0);
}

/** The part to record next: one after `me`'s, but never past the last one. */
export function nextPart(progress: TrackerSummary, me: string | null): number {
  return Math.min(Number(progress.target_value), myPart(progress.people, me) + 1);
}

/** A part number that can be recorded, or `null`. */
export function parsePart(raw: string, progress: TrackerSummary): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const part = Number(trimmed);
  return part >= 1 && part <= Number(progress.target_value) ? part : null;
}
