import { useEffect, useRef } from "react";

import { endAlert } from "./endAlert";

/**
 * W9: once per countdown, when it reaches zero, a notification (if allowed) and the ring (if on
 * for this device). One timeout per run, so it fires in a background tab where ticks slow down.
 * `runKey` names the running countdown (null when none runs); `leftMs` is what is left of it.
 */
export function useEndAlert({
  runKey,
  leftMs,
  ring,
  notice,
}: {
  runKey: string | null;
  leftMs: number;
  ring: boolean;
  notice: { title: string; body: string };
}) {
  const latest = useRef({ leftMs, ring, notice });
  latest.current = { leftMs, ring, notice };
  const fired = useRef<string | null>(null);
  useEffect(() => {
    if (runKey === null || fired.current === runKey) return;
    const id = setTimeout(() => {
      fired.current = runKey;
      const { ring: rings, notice: shown } = latest.current;
      endAlert.notify(shown.title, shown.body);
      if (rings) endAlert.ring();
    }, latest.current.leftMs);
    return () => {
      clearTimeout(id);
    };
  }, [runKey]);
}
