import { invoke } from "@tauri-apps/api/core";
import {
  isPermissionGranted,
  onAction,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";

import { isTauri } from "@/lib/platform";

import type { DesktopNotifier, DesktopPermission } from "./types";

function permissionOf(value: string): DesktopPermission {
  return value === "granted" || value === "denied" ? value : "default";
}

const tauriNotifier: DesktopNotifier = {
  async permission() {
    if (await isPermissionGranted()) return "granted";
    // Browsers keep the answer in Notification.permission; the shell reports only granted.
    return typeof Notification === "undefined" ? "default" : permissionOf(Notification.permission);
  },
  async requestPermission() {
    return permissionOf(await requestPermission());
  },
  show({ title, body, path }) {
    sendNotification({ title, body, extra: path === null ? {} : { path } });
  },
  inFront() {
    return document.visibilityState === "visible" && document.hasFocus();
  },
  onOpen(onOpen) {
    let stop: (() => void) | null = null;
    let cancelled = false;
    void onAction((event) => {
      const path = event.notification?.extra.path;
      // A click on the notification brings the window back (minimized or hidden) first.
      void invoke("focus_main_window");
      if (typeof path === "string") onOpen(path);
    }).then((listener) => {
      if (cancelled) void listener.unregister();
      else stop = () => void listener.unregister();
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  },
};

/** The desktop shell's OS notifications (T4.1.2); `null` in a browser. */
export const desktopNotifier: DesktopNotifier | null = isTauri() ? tauriNotifier : null;
