import type { DesktopNotifier } from "./types";

/** Native builds show notifications through push (T4.2.3); there is no desktop notifier. */
export const desktopNotifier: DesktopNotifier | null = null;
