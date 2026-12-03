import { useTranslation } from "react-i18next";

import { CaloriesScreen } from "@/features/modules";
import { Screen } from "@/features/shell";
import { ModuleRoute } from "@/lib/modules";

/** The calories module's screen (PRD M3); a note while the module is off (M1). */
export default function Calories() {
  const { t } = useTranslation();
  return (
    <Screen title={t("calories.title")}>
      <ModuleRoute moduleKey="calories">
        <CaloriesScreen />
      </ModuleRoute>
    </Screen>
  );
}
