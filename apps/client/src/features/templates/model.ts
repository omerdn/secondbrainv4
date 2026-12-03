import type { Template, TemplateKind, TemplateSource } from "@secondbrain/api-types";

/** Gallery filter order. */
export const templateKinds: readonly TemplateKind[] = [
  "task",
  "routine",
  "goal",
  "tracker",
  "notebook",
];

/** Gallery sections in order (T7.3.3). */
export const templateSources: readonly TemplateSource[] = ["system", "mine", "friend"];

/** Item kinds that can become a template: not pages or add-on module objects. */
export function canBeTemplate(kind: string): kind is TemplateKind {
  return (templateKinds as readonly string[]).includes(kind);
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
