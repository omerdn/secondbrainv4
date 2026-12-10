/** Whether the device lets the app show a notice when a countdown ends. */
export type AlertPermission = "granted" | "denied" | "default" | "unsupported";

/** What happens on this device when a pomodoro reaches zero (W9). */
export interface EndAlert {
  supported: boolean;
  permission: () => Promise<AlertPermission>;
  requestPermission: () => Promise<AlertPermission>;
  /** Unlocks sound from a tap, so the ring can play later in a background tab. */
  prime: () => void;
  notify: (title: string, body: string) => void;
  ring: () => void;
}
