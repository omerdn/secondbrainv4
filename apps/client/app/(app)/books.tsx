import { useTranslation } from "react-i18next";

import { BooksScreen } from "@/features/modules";
import { Screen } from "@/features/shell";
import { ModuleRoute } from "@/lib/modules";

/** The books module's screen (PRD M3); a note while the module is off (M1). */
export default function Books() {
  const { t } = useTranslation();
  return (
    <Screen title={t("books.title")}>
      <ModuleRoute moduleKey="books">
        <BooksScreen />
      </ModuleRoute>
    </Screen>
  );
}
