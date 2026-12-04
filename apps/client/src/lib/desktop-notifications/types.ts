/** Whether the OS lets the app show notifications ("default": not asked yet). */
export type DesktopPermission = "granted" | "denied" | "default";

/** One OS notification; `path` is the screen a click opens. */
export interface DesktopNotice {
  title: string;
  body: string;
  path: string | null;
}

/** OS notifications of the desktop shell (T4.1.2, ARCHITECTURE §14). */
export interface DesktopNotifier {
  permission(): Promise<DesktopPermission>;
  requestPermission(): Promise<DesktopPermission>;
  show(notice: DesktopNotice): void;
  /** True while the app window is visible and focused: the center shows news there. */
  inFront(): boolean;
  /** Calls `onOpen` with the path of every clicked notification; returns the unsubscribe. */
  onOpen(onOpen: (path: string) => void): () => void;
}
