import type { TFunction } from "i18next";

import type { Glance } from "./model";
import type { WidgetTexts } from "./TodayWidget";

/** The widget's texts in the current language. */
export function widgetTexts(glance: Glance | null, t: TFunction): WidgetTexts {
  return {
    title: t("glance.title"),
    routines:
      glance === null
        ? ""
        : t("glance.routines", { done: glance.routinesDone, total: glance.routinesTotal }),
    empty: t("glance.empty"),
    more:
      glance !== null && glance.moreTasks > 0 ? t("glance.more", { n: glance.moreTasks }) : null,
    signedOut: glance === null ? t("glance.signedOut") : null,
  };
}
