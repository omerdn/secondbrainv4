import { AppState } from "react-native";
import {
  registerWidgetTaskHandler,
  requestWidgetUpdate,
  type WidgetTaskHandler,
} from "react-native-android-widget";

import { tokenStore } from "@/features/auth";
import { api, credentials } from "@/lib/api";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { i18n } from "@/lib/i18n";

import { type Glance, todayGlance } from "./model";
import { widgetTexts } from "./texts";
import { TodayWidget } from "./TodayWidget";

/** The widget's name in `app.config.ts`. */
export const WIDGET_NAME = "Today";

/**
 * Reads today as the signed-in user, with the app's own session (V9: only what they see).
 * Signed out (or the session gone) → `null`.
 */
async function readGlance(): Promise<Glance | null> {
  credentials.token ??= await tokenStore.get();
  if (credentials.token === null) return null;
  try {
    return todayGlance(await api.today.get(todayIn(deviceTimeZone())));
  } catch {
    return null;
  }
}

async function renderToday() {
  const glance = await readGlance();
  const t = i18n.t.bind(i18n);
  return <TodayWidget glance={glance} texts={widgetTexts(glance, t)} />;
}

const handler: WidgetTaskHandler = async ({ widgetAction, renderWidget }) => {
  if (widgetAction === "WIDGET_DELETED") return;
  renderWidget(await renderToday());
};

/**
 * Registers the widget's headless handler; call once from the entry file. Leaving the app also
 * redraws the widget, so what was just done there is on the home screen right away.
 */
export function registerWidgets(): void {
  registerWidgetTaskHandler(handler);
  AppState.addEventListener("change", (state) => {
    if (state === "background") refreshWidgets();
  });
}

/** Redraws placed widgets, e.g. after the Today screen loaded or changed. */
export function refreshWidgets(): void {
  void requestWidgetUpdate({ widgetName: WIDGET_NAME, renderWidget: renderToday });
}
