import type { Show, TrackerPersonValue } from "@secondbrain/api-types";

/** Query key of the series list. */
export const SERIES_KEY = ["series"] as const;

/** The highest episode count a series can have (server: `MAX_EPISODES`). */
export const MAX_EPISODES = 10_000;

export type ShowError = "required" | "episodes";

/** A new show's name and episode count (series only), or what is wrong with them. */
export function parseShow(
  name: string,
  kind: Show["kind"],
  episodes: string,
):
  | { name: string; episodes: number | undefined }
  | { field: "name" | "episodes"; error: ShowError } {
  const trimmed = name.trim();
  if (trimmed === "") return { field: "name", error: "required" };
  if (kind === "film") return { name: trimmed, episodes: undefined };
  const count = Number(episodes.trim());
  if (!/^\d+$/.test(episodes.trim()) || count < 1 || count > MAX_EPISODES) {
    return { field: "episodes", error: "episodes" };
  }
  return { name: trimmed, episodes: count };
}

/** The last episode `me` watched, 0 when none. */
export function myEpisode(people: readonly TrackerPersonValue[], me: string | null): number {
  return Number(people.find((person) => person.user_id === me)?.value ?? 0);
}

/** The episode to record next: one after `me`'s, but never past the last one. */
export function nextEpisode(show: Show, me: string | null): number {
  const target = Number(show.progress.target_value);
  return Math.min(target, myEpisode(show.progress.people, me) + 1);
}

/** Whether an episode number can be recorded for `show`. */
export function parseEpisode(raw: string, show: Show): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const episode = Number(trimmed);
  return episode >= 1 && episode <= Number(show.progress.target_value) ? episode : null;
}
