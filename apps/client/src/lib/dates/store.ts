import type { DateFormat } from "@secondbrain/api-types";
import { useSyncExternalStore } from "react";

import { DEFAULT_DATE_FORMAT, formatDayAs } from "./format";

/**
 * The signed-in user's date format (PRD UX9), kept in step with the session by `DateFormatSync`
 * like the UI language. Screens read it with `useDateFormat` so they redraw when it changes.
 */
let current: DateFormat = DEFAULT_DATE_FORMAT;
const listeners = new Set<() => void>();

export function setDateFormat(format: DateFormat): void {
  if (format === current) return;
  current = format;
  for (const listener of listeners) listener();
}

export function getDateFormat(): DateFormat {
  return current;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The current date format; the component redraws when the user changes it. */
export function useDateFormat(): DateFormat {
  return useSyncExternalStore(subscribe, getDateFormat, getDateFormat);
}

/** `day` (`YYYY-MM-DD`) in the user's date format. */
export function formatDay(day: string): string {
  return formatDayAs(day, current);
}
