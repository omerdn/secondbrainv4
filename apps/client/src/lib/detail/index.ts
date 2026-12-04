import { type Href, useGlobalSearchParams, usePathname, useRouter } from "expo-router";
import { useCallback } from "react";

/**
 * Item details open in a modal over the current screen (PRD UX3, ADR-0028). The open item lives
 * in the address as `?detail=<kind>:<id>`, so the link can be shared and the browser's back
 * button closes it.
 */
export type DetailKind = "task" | "routine" | "goal" | "tracker" | "item";

export const DETAIL_PARAM = "detail";
/** Opens a panel of the detail at once, e.g. `people` for "share" (T7.6.6). */
export const DETAIL_PANEL_PARAM = "panel";
export type DetailPanel = "people" | "settings";

const KINDS: readonly DetailKind[] = ["task", "routine", "goal", "tracker", "item"];

export interface DetailTarget {
  kind: DetailKind;
  id: string;
}

/** The detail kind for an item kind: the four modules have their own detail, the rest share one. */
export function detailKindOf(itemKind: string): DetailKind {
  return (KINDS as readonly string[]).includes(itemKind) && itemKind !== "item"
    ? (itemKind as DetailKind)
    : "item";
}

export function detailParam(target: DetailTarget): string {
  return `${target.kind}:${target.id}`;
}

/** Reads `?detail=`; anything malformed means no detail. */
export function parseDetail(value: unknown): DetailTarget | null {
  const raw = Array.isArray(value) ? (value[0] as unknown) : value;
  if (typeof raw !== "string") return null;
  const at = raw.indexOf(":");
  if (at <= 0) return null;
  const kind = raw.slice(0, at);
  const id = raw.slice(at + 1);
  if (id === "" || !(KINDS as readonly string[]).includes(kind)) return null;
  return { kind: kind as DetailKind, id };
}

/** The screen a detail sits on when it is opened from a link: its module, or Today. */
const HOME: Record<DetailKind, string> = {
  task: "/tasks",
  routine: "/routines",
  goal: "/goals",
  tracker: "/trackers",
  item: "/",
};

/** A shareable address of an item's detail (old `/tasks/<id>` style links redirect here). */
export function detailHref(target: DetailTarget): string {
  return `${HOME[target.kind]}?${DETAIL_PARAM}=${encodeURIComponent(detailParam(target))}`;
}

/** The current address with `detail` set to `target` (or removed when null). */
export function withDetail(
  pathname: string,
  params: Record<string, string | string[] | undefined>,
  target: DetailTarget | null,
  panel?: DetailPanel,
): string {
  const segments = new Set(pathname.split("/").map((part) => decodeURIComponent(part)));
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (key === DETAIL_PARAM || key === DETAIL_PANEL_PARAM || value === undefined) continue;
    const first = Array.isArray(value) ? value[0] : value;
    // Dynamic route segments come back as params too; they already are in the path.
    if (first === undefined || segments.has(first)) continue;
    query.set(key, first);
  }
  if (target !== null) query.set(DETAIL_PARAM, detailParam(target));
  if (target !== null && panel !== undefined) query.set(DETAIL_PANEL_PARAM, panel);
  const search = query.toString();
  return search === "" ? pathname : `${pathname}?${search}`;
}

// Details this session pushed onto the history; closing one goes back instead of replacing, so
// the browser's history does not fill up with closed details.
let pushed = 0;

/** Forget pushed details (the detail was closed some other way, e.g. the browser's back button). */
export function resetDetailHistory() {
  pushed = 0;
}

/** Opens and closes item details over the current screen. */
export function useDetail() {
  const router = useRouter();
  const pathname = usePathname();
  const params = useGlobalSearchParams<Record<string, string | string[]>>();
  const current = parseDetail(params[DETAIL_PARAM]);
  const rawPanel = params[DETAIL_PANEL_PARAM];
  const panel: DetailPanel | null =
    rawPanel === "people" || rawPanel === "settings" ? rawPanel : null;
  const open = useCallback(
    (itemKind: string, id: string, openPanel?: DetailPanel) => {
      pushed += 1;
      const target = { kind: detailKindOf(itemKind), id };
      const href = withDetail(pathname, params, target, openPanel) as Href;
      router.push(href);
    },
    [router, pathname, params],
  );
  const close = useCallback(() => {
    if (pushed > 0 && router.canGoBack()) {
      pushed -= 1;
      router.back();
      return;
    }
    pushed = 0;
    const href = withDetail(pathname, params, null) as Href;
    router.replace(href);
  }, [router, pathname, params]);
  return { current, panel, open, close };
}

/**
 * Opens any item where it belongs: notebook pages as their own screen (PRD Y6), everything else as
 * a detail modal over the current screen.
 */
export function useOpenItem() {
  const router = useRouter();
  const { open } = useDetail();
  return useCallback(
    (itemKind: string, id: string, panel?: DetailPanel) => {
      if (itemKind === "page") {
        router.push(`/pages/${encodeURIComponent(id)}` as Href);
        return;
      }
      open(itemKind, id, panel);
    },
    [router, open],
  );
}

/**
 * Follows an in-app address: a detail address (`…?detail=`) opens the detail over the current
 * screen; any other address is navigated to.
 */
export function useOpenPath() {
  const router = useRouter();
  const { open } = useDetail();
  return useCallback(
    (path: string) => {
      const query = path.includes("?") ? path.slice(path.indexOf("?") + 1) : "";
      const target = parseDetail(new URLSearchParams(query).get(DETAIL_PARAM));
      if (target !== null) {
        open(target.kind, target.id);
        return;
      }
      const href = path as Href;
      router.push(href);
    },
    [router, open],
  );
}
