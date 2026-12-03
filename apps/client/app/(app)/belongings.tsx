import { useTranslation } from "react-i18next";

import { BelongingsScreen } from "@/features/modules";
import { Screen } from "@/features/shell";
import { ModuleRoute } from "@/lib/modules";

/** The belongings module's screen (PRD M3); a note while the module is off (M1). */
export default function Belongings() {
  const { t } = useTranslation();
  return (
    <Screen title={t("belongings.title")}>
      <ModuleRoute moduleKey="belongings">
        <BelongingsScreen />
      </ModuleRoute>
    </Screen>
  );
}
