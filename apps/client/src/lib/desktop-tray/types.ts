/** What the menu bar shows, already translated (mirrors the shell's `TrayGlance`). */
export interface TrayGlance {
  title: string | null;
  header: string | null;
  items: { label: string; path: string }[];
  open_label: string;
  quit_label: string;
}

/** The desktop shell's menu bar entry (T7.3.2). */
export interface DesktopTray {
  set(glance: TrayGlance): Promise<void>;
  /** Calls `onOpen` with the in-app path of every clicked task; returns the unsubscribe. */
  onOpen(onOpen: (path: string) => void): () => void;
}
