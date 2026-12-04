import { detailHref, detailKindOf } from "@/lib/detail";

/**
 * A shareable address of an item: notebook pages have their own screen; everything else opens as
 * a detail modal over its module's screen (PRD UX3, ADR-0028).
 */
export function itemPath(kind: string, id: string): string {
  if (kind === "page") return `/pages/${encodeURIComponent(id)}`;
  return detailHref({ kind: detailKindOf(kind), id });
}
