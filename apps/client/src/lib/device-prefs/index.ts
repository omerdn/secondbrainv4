import { useCallback, useEffect, useState } from "react";

import { prefStorage } from "./storage";

export { prefStorage };

/**
 * A layout preference remembered on this device (T7.6.14), such as a collapsed side column.
 * Starts at `fallback` and switches to the stored value once it is read.
 */
export function useDevicePref(key: string, fallback: boolean): [boolean, (next: boolean) => void] {
  const [value, setValue] = useState(fallback);
  useEffect(() => {
    let alive = true;
    void prefStorage.load(key).then((raw) => {
      if (alive && (raw === "true" || raw === "false")) setValue(raw === "true");
    });
    return () => {
      alive = false;
    };
  }, [key]);
  const set = useCallback(
    (next: boolean) => {
      setValue(next);
      void prefStorage.save(key, String(next));
    },
    [key],
  );
  return [value, set];
}
