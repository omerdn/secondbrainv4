import type { Template } from "@secondbrain/api-types";

/** Gallery sections in order (T7.3.3, ŞB3): one's own split into kept and shared. */
export type TemplateSection = "system" | "mine" | "shared" | "friend";
export const templateSections: readonly TemplateSection[] = ["system", "mine", "shared", "friend"];

/** The section a template shows in: "Paylaştıklarım" for one's own shared ones (ŞB3). */
export function sectionOf(template: Template): TemplateSection {
  if (template.source !== "mine") return template.source;
  return template.visibility === "private" ? "mine" : "shared";
}

/** Templates grouped by section, empty ones left out, gallery order kept. */
export function bySource(
  templates: readonly Template[],
): { source: TemplateSection; templates: Template[] }[] {
  return templateSections
    .map((source) => ({ source, templates: templates.filter((t) => sectionOf(t) === source) }))
    .filter((group) => group.templates.length > 0);
}

/** Only a goal becomes a template; it carries what is linked to it (ŞB1, ŞB2). */
export function canBeTemplate(kind: string): kind is "goal" {
  return kind === "goal";
}

/** `YYYY-MM-DD` that is a real calendar day. */
export function isDay(value: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const parsed = new Date(`${value}T00:00:00Z`);
  return !Number.isNaN(parsed.getTime()) && parsed.toISOString().slice(0, 10) === value;
}
