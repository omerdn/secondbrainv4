import { useApi } from "@secondbrain/api-client/react";
import { useQuery } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import type { TFunction } from "i18next";
import { useEffect, useMemo, useRef } from "react";
import { useTranslation } from "react-i18next";

import { deviceTimeZone, todayIn } from "@/lib/dates";
import { type DesktopTray as Tray, desktopTray, type TrayGlance } from "@/lib/desktop-tray";

import { type Glance, todayGlance } from "./model";

/** The menu bar lines of a glance; `null` while signed out or loading (no tasks). Pure. */
export function trayGlance(glance: Glance | null, t: TFunction): TrayGlance {
  const base = { open_label: t("glance.open"), quit_label: t("glance.quit") };
  if (glance === null) return { title: null, header: null, items: [], ...base };
  const routines = t("glance.routines", { done: glance.routinesDone, total: glance.routinesTotal });
  return {
    title:
      glance.routinesTotal > 0
        ? `${String(glance.routinesDone)}/${String(glance.routinesTotal)}`
        : null,
    header: `${t("glance.title")} · ${routines}`,
    items: [
      ...glance.tasks.map((task) => ({
        label: `${task.overdue ? "! " : ""}${task.title}`,
        path: task.path,
      })),
      ...(glance.moreTasks > 0
        ? [{ label: t("glance.more", { n: glance.moreTasks }), path: "/" }]
        : []),
    ],
    ...base,
  };
}

/**
 * Keeps the macOS menu bar (Windows/Linux tray) in step with Today (T7.3.2): the same data
 * the Today screen shows, read as the signed-in user (V9). Mounted inside the signed-in
 * layout; on sign-out it clears the tasks. Renders nothing.
 */
export function DesktopTray({ tray = desktopTray }: { tray?: Tray | null }) {
  const { t } = useTranslation();
  const api = useApi();
  const router = useRouter();
  const today = todayIn(deviceTimeZone());
  const screen = useQuery({
    queryKey: ["today", today],
    queryFn: () => api.today.get(today),
    enabled: tray !== null,
  });
  const glance = useMemo(
    () => (screen.data === undefined ? null : todayGlance(screen.data, 6)),
    [screen.data],
  );

  // The latest translations, for clearing the menu on unmount without re-running the effect.
  const clear = useRef(trayGlance(null, t));
  clear.current = trayGlance(null, t);

  useEffect(() => {
    if (tray === null) return;
    void tray.set(trayGlance(glance, t)).catch(() => undefined);
  }, [tray, glance, t]);

  useEffect(() => {
    if (tray === null) return;
    return () => {
      void tray.set(clear.current).catch(() => undefined);
    };
  }, [tray]);

  useEffect(() => {
    if (tray === null) return;
    return tray.onOpen((path) => {
      // Assigned first: CI has no generated typed routes, where Href is plain string.
      const href = path as Href;
      router.push(href);
    });
  }, [tray, router]);
  return null;
}
