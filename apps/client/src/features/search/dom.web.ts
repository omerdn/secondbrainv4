import { detailHref, detailKindOf } from "@/lib/detail";
import { isTauri } from "@/lib/platform";

/** ⌘↵: opens the item in another browser tab. The desktop app has no tabs. */
export function openInNewTab(kind: string, id: string): boolean {
  if (isTauri()) return false;
  const path =
    kind === "page"
      ? `/pages/${encodeURIComponent(id)}`
      : detailHref({ kind: detailKindOf(kind), id });
  window.open(path, "_blank", "noopener");
  return true;
}

/** Keeps the row the arrows moved to inside the list's visible part. */
export function reveal(id: string): void {
  document.getElementById(id)?.scrollIntoView({ block: "nearest" });
}
