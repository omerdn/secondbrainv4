import type { Template, TemplateSource } from "@secondbrain/api-types";

/** Gallery sections in order (T7.3.3). */
export const templateSources: readonly TemplateSource[] = ["system", "mine", "friend"];

/** Only a goal becomes a template; it carries what is linked to it (ŞB1, ŞB2). */
export function canBeTemplate(kind: string): kind is "goal" {
  return kind === "goal";
}

/** Templates grouped by where they come from, empty groups left out, gallery order kept. */
export function bySource(
  templates: readonly Template[],
): { source: TemplateSource; templates: Template[] }[] {
  return templateSources
    .map((source) => ({ source, templates: templates.filter((t) => t.source === source) }))
    .filter((group) => group.templates.length > 0);
}

/** `YYYY-MM-DD` that is a real calendar day. */
export function isDay(value: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const parsed = new Date(`${value}T00:00:00Z`);
  return !Number.isNaN(parsed.getTime()) && parsed.toISOString().slice(0, 10) === value;
}
