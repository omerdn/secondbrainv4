import { isDay } from "@/lib/dates";
import { normalizeMoney } from "@/lib/decimal";

/** Query key of the budget overview; category summaries live under `["tracker", id]`. */
export const BUDGET_KEY = ["budget"] as const;

export type CategoryError = "required" | "invalidNumber" | "positive";

/** A new category's name and monthly limit, or what is wrong with them. */
export function parseCategory(
  name: string,
  limit: string,
  language: string,
): { name: string; limit: string } | { field: "name" | "limit"; error: CategoryError } {
  const trimmed = name.trim();
  if (trimmed === "") return { field: "name", error: "required" };
  const value = normalizeMoney(limit, language);
  if (value === null) return { field: "limit", error: "invalidNumber" };
  if (Number(value) <= 0) return { field: "limit", error: "positive" };
  return { name: trimmed, limit: value };
}

/** How full a category's bar is, 0 to 1. */
export function spentShare(spent: string | null, limit: string): number {
  const share = Number(spent ?? 0) / Number(limit);
  return Number.isFinite(share) ? Math.min(1, Math.max(0, share)) : 0;
}

/** Query key of the subscriptions list; under `BUDGET_KEY`, so a budget refresh reloads it. */
export const SUBSCRIPTIONS_KEY = ["budget", "subscriptions"] as const;

export type SubscriptionField = "name" | "amount" | "firstRenewal" | "remindDays";
export type SubscriptionError = "required" | "invalidNumber" | "positive" | "invalidDay" | "remind";

/** The highest number of days before a renewal a reminder can be (PRD M2). */
export const MAX_REMIND_DAYS = 30;

/** A new subscription's fields, or the first one that is wrong. An empty reminder means none. */
export function parseSubscription(
  input: { name: string; amount: string; firstRenewal: string; remindDays: string },
  language: string,
):
  | { name: string; amount: string; firstRenewal: string; remindDays: number | undefined }
  | { field: SubscriptionField; error: SubscriptionError } {
  const name = input.name.trim();
  if (name === "") return { field: "name", error: "required" };
  const amount = normalizeMoney(input.amount, language);
  if (amount === null) return { field: "amount", error: "invalidNumber" };
  if (Number(amount) <= 0) return { field: "amount", error: "positive" };
  const firstRenewal = input.firstRenewal.trim();
  if (!isDay(firstRenewal)) return { field: "firstRenewal", error: "invalidDay" };
  const remind = input.remindDays.trim();
  if (remind === "") return { name, amount, firstRenewal, remindDays: undefined };
  const days = Number(remind);
  if (!/^\d+$/.test(remind) || days > MAX_REMIND_DAYS) {
    return { field: "remindDays", error: "remind" };
  }
  return { name, amount, firstRenewal, remindDays: days };
}
