import type { DesktopTray } from "./types";

/** Native builds have no menu bar entry. */
export const desktopTray: DesktopTray | null = null;
