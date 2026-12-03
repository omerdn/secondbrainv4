/** Query key of the calorie limits; a limit's entries live under `["tracker", id]`. */
export const CALORIES_KEY = ["calories"] as const;

/** The highest daily limit (server: `MAX_DAILY_LIMIT`). */
export const MAX_DAILY_LIMIT = 20_000;

/** A whole number of kcal from 1 to `max`, or `null`. */
export function parseKcal(raw: string, max: number): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const kcal = Number(trimmed);
  return kcal >= 1 && kcal <= max ? kcal : null;
}

/** How full the day's bar is, 0 to 1. */
export function dayShare(value: string | null, limit: string): number {
  const share = Number(value ?? 0) / Number(limit);
  return Number.isFinite(share) ? Math.min(1, Math.max(0, share)) : 0;
}
