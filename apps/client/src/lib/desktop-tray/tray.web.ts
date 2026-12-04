import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import { isTauri } from "@/lib/platform";

import type { DesktopTray } from "./types";

const tauriTray: DesktopTray = {
  async set(glance) {
    await invoke("set_tray_glance", { glance });
  },
  onOpen(onOpen) {
    let stop: (() => void) | null = null;
    let cancelled = false;
    void listen<string>("tray-open", (event) => {
      onOpen(event.payload);
    }).then((unlisten) => {
      if (cancelled) unlisten();
      else stop = unlisten;
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  },
};

/** The shell's menu bar entry (T7.3.2); `null` in a browser. */
export const desktopTray: DesktopTray | null = isTauri() ? tauriTray : null;
