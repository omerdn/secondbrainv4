import type { IconMeaning } from "@secondbrain/ui";

import type { Catalog } from "@/lib/i18n/locales/tr";

/** A meaning from the shared icon dictionary (PRD UX1, ADR-0031). */
export type IconName = IconMeaning;

/** Section key; its label is `nav.<key>` in the catalogs. */
export type Section = keyof Catalog["nav"];

/**
 * Where a destination sits (PRD UX6, E7.8): the sidebar's three groups, its quiet bottom
 * (archive, trash) or the top bar.
 */
export type NavGroup = "focus" | "track" | "organize" | "bottom" | "top";

/** One top-level destination of the app (PRD §6). */
export interface Destination {
  key: Section;
  href: string;
  icon: IconName;
  /** Has its own bottom tab on phones; the others are under "More". */
  tab: boolean;
  group: NavGroup;
}

/** An add-on module's entry: its label comes from the module (M1, T6.1.2). */
export interface ModuleDestination {
  key: `module:${string}`;
  href: string;
  icon: IconName;
  label: string;
}

/**
 * Top-level sections in display order; labels come from `nav.<key>` (T0.4.7). Modules (PRD §12)
 * will register more destinations through the module registry (ARCHITECTURE §13).
 */
export const destinations: readonly Destination[] = [
  { key: "today", href: "/", icon: "today", tab: true, group: "focus" },
  { key: "tasks", href: "/tasks", icon: "task", tab: true, group: "focus" },
  { key: "routines", href: "/routines", icon: "routine", tab: true, group: "focus" },
  { key: "goals", href: "/goals", icon: "goal", tab: false, group: "focus" },
  { key: "trackers", href: "/trackers", icon: "tracker", tab: false, group: "track" },
  { key: "session", href: "/session", icon: "session", tab: false, group: "track" },
  { key: "notebooks", href: "/notebooks", icon: "notebook", tab: false, group: "track" },
  { key: "teams", href: "/teams", icon: "teams", tab: false, group: "organize" },
  { key: "friends", href: "/friends", icon: "friends", tab: false, group: "organize" },
  { key: "templates", href: "/templates", icon: "templates", tab: false, group: "organize" },
  { key: "tags", href: "/tags", icon: "tag", tab: false, group: "organize" },
  { key: "views", href: "/views", icon: "views", tab: false, group: "organize" },
  { key: "archive", href: "/archive", icon: "archive", tab: false, group: "bottom" },
  { key: "trash", href: "/trash", icon: "trash", tab: false, group: "bottom" },
  { key: "calendar", href: "/calendar", icon: "calendar", tab: false, group: "top" },
  {
    key: "notifications",
    href: "/notifications",
    icon: "notifications",
    tab: false,
    group: "top",
  },
];

export const settings: Destination = {
  key: "settings",
  href: "/settings",
  icon: "settings",
  tab: false,
  group: "top",
};

export const more: Destination = {
  key: "more",
  href: "/more",
  icon: "more",
  tab: true,
  group: "top",
};

/** Destinations the wide top bar carries instead of the sidebar (PRD UX6, E7.8). */
export const topBarKeys: readonly Section[] = destinations
  .filter((d) => d.group === "top")
  .map((d) => d.key);

/** The sidebar's labelled groups, in order (PRD UX6): Odak, Takip, Düzen. */
export const sidebarGroups = ["focus", "track", "organize"] as const;
export type SidebarGroup = (typeof sidebarGroups)[number];

/** A group's destinations, in display order. */
export function groupDestinations(group: NavGroup): readonly Destination[] {
  return destinations.filter((d) => d.group === group);
}

/** What the sidebar lists on wide screens: everything but the top bar's entries. */
export const sidebarDestinations: readonly Destination[] = destinations.filter(
  (d) => d.group !== "top",
);

/** Bottom tabs on phones: the primary destinations plus "More" (the "+" sits in the middle). */
export const tabs: readonly Destination[] = [...destinations.filter((d) => d.tab), more];

/** What "More" lists: every destination without its own tab, then settings. */
export const moreItems: readonly Destination[] = [...destinations.filter((d) => !d.tab), settings];

/** Whether `pathname` is inside `href` (`/` only matches itself). */
export function isActive(pathname: string, href: string): boolean {
  if (href === "/") return pathname === "/";
  return pathname === href || pathname.startsWith(`${href}/`);
}

/** The bottom tab to highlight: a destination under "More" highlights "More". */
export function activeTab(pathname: string): Section | null {
  const direct = tabs.find((tab) => tab.key !== "more" && isActive(pathname, tab.href));
  if (direct !== undefined) return direct.key;
  return [more, ...moreItems].some((item) => isActive(pathname, item.href)) ? "more" : null;
}
