import { type Href, useGlobalSearchParams, usePathname, useRouter } from "expo-router";
import { useCallback } from "react";

/**
 * Settings open in a modal over the current screen (PRD UX6). Whether it is open lives in the
 * address as `?settings=1`, so the browser's back button closes it and `/settings` links work.
 */
export const SETTINGS_PARAM = "settings";

/** The current address with `settings` set or removed; other query parameters are kept. */
export function withSettings(
  pathname: string,
  params: Record<string, string | string[] | undefined>,
  open: boolean,
): string {
  const segments = new Set(pathname.split("/").map((part) => decodeURIComponent(part)));
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (key === SETTINGS_PARAM || value === undefined) continue;
    const first = Array.isArray(value) ? value[0] : value;
    // Dynamic route segments come back as params too; they already are in the path.
    if (first === undefined || segments.has(first)) continue;
    query.set(key, first);
  }
  if (open) query.set(SETTINGS_PARAM, "1");
  const search = query.toString();
  return search === "" ? pathname : `${pathname}?${search}`;
}

// Whether this session pushed the open settings onto the history; closing then goes back.
let pushed = false;

/** Opens and closes the settings modal over the current screen. */
export function useSettingsModal() {
  const router = useRouter();
  const pathname = usePathname();
  const params = useGlobalSearchParams<Record<string, string | string[]>>();
  const isOpen = params[SETTINGS_PARAM] !== undefined;
  const open = useCallback(() => {
    if (isOpen) return;
    pushed = true;
    const href = withSettings(pathname, params, true) as Href;
    router.push(href);
  }, [router, pathname, params, isOpen]);
  const close = useCallback(() => {
    if (pushed && router.canGoBack()) {
      pushed = false;
      router.back();
      return;
    }
    pushed = false;
    const href = withSettings(pathname, params, false) as Href;
    router.replace(href);
  }, [router, pathname, params]);
  return { isOpen, open, close };
}
