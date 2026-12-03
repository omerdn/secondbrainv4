import { useTranslation } from "react-i18next";

import { SeriesScreen } from "@/features/modules";
import { Screen } from "@/features/shell";
import { ModuleRoute } from "@/lib/modules";

/** The series module's screen (PRD M3); a note while the module is off (M1). */
export default function Series() {
  const { t } = useTranslation();
  return (
    <Screen title={t("series.title")}>
      <ModuleRoute moduleKey="series">
        <SeriesScreen />
      </ModuleRoute>
    </Screen>
  );
}
