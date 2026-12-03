import { useTranslation } from "react-i18next";

import { BudgetScreen } from "@/features/modules";
import { Screen } from "@/features/shell";
import { ModuleRoute } from "@/lib/modules";

/** The budget module's screen (PRD M2); a note while the module is off (M1). */
export default function Budget() {
  const { t } = useTranslation();
  return (
    <Screen title={t("budget.title")}>
      <ModuleRoute moduleKey="budget">
        <BudgetScreen />
      </ModuleRoute>
    </Screen>
  );
}
