import type { EndAlert } from "./endAlertTypes";

/** Native builds get no end alert until a native notification package ships (ADR-0026). */
export const endAlert: EndAlert = {
  supported: false,
  permission: () => Promise.resolve("unsupported"),
  requestPermission: () => Promise.resolve("unsupported"),
  prime: () => undefined,
  notify: () => undefined,
  ring: () => undefined,
};
