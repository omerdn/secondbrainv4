import type { Wrapped, WrappedPeriod } from "@secondbrain/api-types";
import type { TFunction } from "i18next";

import type { ShareCard } from "@/lib/share-image";

/** The periods with a Wrapped card, shortest first (OZ2). */
export const wrappedPeriods: readonly WrappedPeriod[] = ["week", "month", "year"];

function parse(date: string): Date {
  const [y, m, d] = date.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, d ?? 1);
}

function shortDate(date: string, language: string): string {
  return parse(date).toLocaleDateString(language, { day: "numeric", month: "short" });
}

/** Minutes as "12 sa 5 dk" / "12 h 5 min". */
export function duration(minutes: number, t: TFunction): string {
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return t("notifications.summary.minutes", { count: rest });
  if (rest === 0) return t("notifications.summary.hours", { count: hours });
  return `${t("notifications.summary.hours", { count: hours })} ${t("notifications.summary.minutes", { count: rest })}`;
}

/** The card's title: "Geçen haftan", "Kasım ayın", "2025 yılın". */
export function wrappedTitle(w: Wrapped, t: TFunction, language: string, image = false): string {
  const month = parse(w.start).toLocaleDateString(language, { month: "long" });
  const year = String(parse(w.start).getFullYear());
  const base = image ? "wrapped.imageTitle" : "wrapped.title";
  if (w.period === "week") return t(`${base}.week`);
  if (w.period === "month") return t(`${base}.month`, { month });
  return t(`${base}.year`, { year });
}

export function wrappedRange(w: Wrapped, language: string): string {
  return `${shortDate(w.start, language)} – ${shortDate(w.end, language)}`;
}

/** The headline numbers (OZ3). */
export function wrappedStats(w: Wrapped, t: TFunction): { label: string; value: string }[] {
  return [
    { label: t("wrapped.tasks"), value: String(w.tasks_completed) },
    {
      label: t("wrapped.routineDays"),
      value: t("wrapped.routineDaysOf", {
        done: w.routine_days_done,
        due: w.routine_days_scheduled,
      }),
    },
    { label: t("wrapped.streak"), value: t("wrapped.streakDays", { n: w.longest_streak }) },
    { label: t("wrapped.work"), value: duration(w.summary.work_minutes, t) },
  ];
}

/**
 * The lines under the numbers: top routine, most worked-on item and goals. On the image only
 * titles of the user's own items appear (OZ4); others are left out.
 */
export function wrappedLines(w: Wrapped, t: TFunction, ownOnly: boolean): string[] {
  const own = new Set(w.own);
  const may = (id: string | null) => !ownOnly || id === null || own.has(id);
  const lines: string[] = [];
  const routine = [...w.summary.routines]
    .filter((r) => r.done_days > 0 && may(r.routine_id))
    .sort((a, b) => b.done_days - a.done_days)[0];
  if (routine !== undefined) lines.push(`${t("wrapped.topRoutine")}: ${routine.title}`);
  const session = w.summary.sessions.find((s) => may(s.item_id));
  if (session !== undefined) {
    lines.push(`${t("wrapped.topWork")}: ${session.title} · ${duration(session.minutes, t)}`);
  }
  for (const goal of w.summary.goals
    .filter((g) => g.actual_percent > 0 && may(g.goal_id))
    .slice(0, 2)) {
    lines.push(t("wrapped.goal", { title: goal.title, actual: goal.actual_percent }));
  }
  return lines;
}

/** What goes on the shareable image (OZ4, OZ6). */
export function wrappedCard(w: Wrapped, t: TFunction, language: string, app: string): ShareCard {
  return {
    title: wrappedTitle(w, t, language, true),
    subtitle: wrappedRange(w, language),
    stats: wrappedStats(w, t),
    lines: wrappedLines(w, t, true),
    footer: app,
    name: `${app.toLowerCase()}-${w.period}-${w.start}`,
  };
}
