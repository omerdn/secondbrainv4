import { desktopNotifier } from "@/lib/desktop-notifications";

import type { AlertPermission, EndAlert } from "./endAlertTypes";

function browserPermission(): AlertPermission {
  if (typeof Notification === "undefined") return "unsupported";
  const value = Notification.permission;
  return value === "granted" || value === "denied" ? value : "default";
}

type AudioContextClass = typeof AudioContext;

let audio: AudioContext | null = null;

function context(): AudioContext | null {
  if (audio !== null) return audio;
  const Ctor = (globalThis as { AudioContext?: AudioContextClass }).AudioContext;
  if (Ctor === undefined) return null;
  audio = new Ctor();
  return audio;
}

/** Three short soft tones; synthesized, so there is no sound file to ship. */
function playRing(ctx: AudioContext) {
  const start = ctx.currentTime + 0.05;
  [0, 0.35, 0.7].forEach((offset, i) => {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.value = i === 2 ? 1046.5 : 880;
    const at = start + offset;
    gain.gain.setValueAtTime(0.0001, at);
    gain.gain.exponentialRampToValueAtTime(0.25, at + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.3);
    osc.connect(gain).connect(ctx.destination);
    osc.start(at);
    osc.stop(at + 0.32);
  });
}

/** Browser notifications and a WebAudio ring; the desktop shell notifies through the OS. */
export const endAlert: EndAlert = {
  supported: true,
  permission() {
    return desktopNotifier === null
      ? Promise.resolve(browserPermission())
      : desktopNotifier.permission();
  },
  async requestPermission() {
    if (desktopNotifier !== null) return desktopNotifier.requestPermission();
    if (typeof Notification === "undefined") return "unsupported";
    await Notification.requestPermission();
    return browserPermission();
  },
  prime() {
    const ctx = context();
    if (ctx !== null && ctx.state === "suspended") void ctx.resume();
  },
  notify(title, body) {
    if (desktopNotifier !== null) {
      desktopNotifier.show({ title, body, path: "/session" });
      return;
    }
    if (browserPermission() !== "granted") return;
    const notice = new Notification(title, { body, tag: "session-end" });
    notice.onclick = () => {
      window.focus();
      notice.close();
    };
  },
  ring() {
    const ctx = context();
    if (ctx === null) return;
    if (ctx.state === "suspended") {
      void ctx.resume().then(() => {
        playRing(ctx);
      });
      return;
    }
    playRing(ctx);
  },
};
