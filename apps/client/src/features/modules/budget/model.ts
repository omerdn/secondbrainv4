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
