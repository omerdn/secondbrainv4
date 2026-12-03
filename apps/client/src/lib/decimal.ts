const DECIMAL = /^-?\d{1,16}(\.\d{1,4})?$/;

/** What the user typed as a decimal string the API accepts; a comma also works (`12,5`). */
export function normalizeDecimal(raw: string): string | null {
  const value = raw.trim().replace(",", ".");
  return DECIMAL.test(value) ? value : null;
}

const GROUPED_TR = /^\d{1,3}(\.\d{3})+(,\d{1,4})?$/;

/**
 * [`normalizeDecimal`] for money: in Turkish a dot groups thousands (`2.500` is two thousand
 * five hundred, `1.250,50` too), as people write prices.
 */
export function normalizeMoney(raw: string, language: string): string | null {
  const trimmed = raw.trim();
  if (language.startsWith("tr") && GROUPED_TR.test(trimmed)) {
    return normalizeDecimal(trimmed.replaceAll(".", ""));
  }
  return normalizeDecimal(trimmed);
}

/** A decimal string for display, with the language's decimal mark. Never rounds. */
export function formatAmount(value: string | number, language: string): string {
  const text = String(value);
  return language.startsWith("tr") ? text.replace(".", ",") : text;
}
