/** Human-readable plans and days for the routine screens (PRD R1). */
import type { DateFormat } from "@secondbrain/api-types";
import type { TFunction } from "i18next";

import { formatDayAs } from "@/lib/dates";

import { buildRrule, parseRules, type RoutineForm, WEEKDAYS } from "./recurrence";

/** `day` (`YYYY-MM-DD`) with its weekday in the language and the date in `format`, e.g. "Pzt 23.11.2026". */
export function formatDay(day: string, locale: string, format: DateFormat): string {
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" }).format(
    new Date(`${day}T00:00:00Z`),
  );
  return `${weekday} ${formatDayAs(day, format)}`;
}

/** A month and day in the language, e.g. "8 Mart". */
export function formatMonthDay(month: number, day: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", timeZone: "UTC" }).format(
    new Date(Date.UTC(2000, month - 1, day)),
  );
}

/** The month's name in the language. */
export function monthName(month: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { month: "long", timeZone: "UTC" }).format(
    new Date(Date.UTC(2000, month - 1, 1)),
  );
}

/** One sentence for the plan, e.g. "2 haftada bir: Pzt, Per"; "Özel plan" for mixed rules. */
export function describePlan(rrule: string, t: TFunction, locale: string): string {
  const rules = parseRules(rrule);
  const first = rules?.[0];
  if (rules === null || first === undefined) {
    return t("routines.summary.custom");
  }
  const same = rules.every((r) => r.freq === first.freq && r.interval === first.interval);
  if (!same || (first.freq !== "yearly" && rules.length > 1)) {
    return t("routines.summary.custom");
  }
  const count = first.interval;
  switch (first.freq) {
    case "daily":
      return t("routines.summary.daily", { count });
    case "weekly": {
      const days = first.byDay
        .map((index) => WEEKDAYS[index])
        .filter((code) => code !== undefined)
        .map((code) => t(`routines.weekday.${code}`))
        .join(", ");
      return t("routines.summary.weekly", { count, days });
    }
    case "monthly": {
      const days = first.byMonthDay
        .map((d) => (d < 0 ? t("routines.lastDay") : String(d)))
        .join(", ");
      return t("routines.summary.monthly", { count, days });
    }
    case "yearly": {
      const days = rules
        .flatMap((r) =>
          r.byMonth.flatMap((m) => r.byMonthDay.map((d) => formatMonthDay(m, d, locale))),
        )
        .join(", ");
      return t("routines.summary.yearly", { count, days });
    }
  }
}

/** The Turkish distributive suffix ("3'er", "2'şer", "6'şar") of a whole number. */
export function distributiveTr(n: number): string {
  const units = ["", "er", "şer", "er", "er", "er", "şar", "şer", "er", "ar"];
  const tens = ["", "ar", "şer", "ar", "ar", "şer", "ar", "er", "er", "ar"];
  const suffix =
    n % 10 !== 0
      ? units[n % 10]
      : n % 100 !== 0
        ? tens[(n % 100) / 10]
        : n % 1000 !== 0
          ? "er"
          : "er";
  return `${String(n)}'${suffix ?? "er"}`;
}

/** How a shared routine is completed, as one choice (R5, R6): turns are a pool with a rotation. */
export type CompletionChoice = "pool" | "individual" | "turns";

export function completionChoice(
  mode: "pool" | "individual",
  rotation: string | null,
): CompletionChoice {
  return mode === "individual" ? "individual" : rotation === null ? "pool" : "turns";
}

/**
 * The choice in plain words for a daily target (R5, T7.7.30): "Biri yapsa yeter" or "Toplam 3 kez
 * (kim yaparsa)", "Herkes yapmalı" or "Herkes 3'er kez", "Sırayla".
 */
export function describeCompletion(
  choice: CompletionChoice,
  target: number,
  t: TFunction,
  locale: string,
): string {
  if (choice === "turns") {
    return t("routines.shared.choice.turns");
  }
  if (target === 1) {
    return t(`routines.shared.choice.${choice}One`);
  }
  return t(`routines.shared.choice.${choice}Many`, {
    count: target,
    each: locale.startsWith("tr") ? distributiveTr(target) : String(target),
  });
}

/** The plan being typed in one line, e.g. "Her hafta: Pzt, Çar · günde 1 kez · 09:00". */
export function planLine(form: RoutineForm, t: TFunction, locale: string): string {
  const interval = Number(form.interval.trim());
  const rrule = Number.isInteger(interval) && interval >= 1 ? buildRrule(form, interval) : "";
  const target = Number(form.dailyTarget.trim());
  return [
    rrule === "" ? "" : describePlan(rrule, t, locale),
    Number.isInteger(target) && target >= 1 ? t("routines.card.perDay", { count: target }) : "",
    form.reminders.join(", "),
  ]
    .filter((part) => part !== "")
    .join(" · ");
}
