/**
 * Add-on modules (PRD M1, ARCHITECTURE §13, T6.1.2). Each module lives in `./<name>` and is
 * registered here with `registerModule` from `@/lib/modules`; the app imports this file once,
 * from its root layout.
 */
import { registerModule } from "@/lib/modules";

import { BudgetCardBody, BudgetWidget } from "./budget";

registerModule({
  key: "budget",
  label: (t) => t("budget.title"),
  href: "/budget",
  icon: "wallet-outline",
  HomeWidget: BudgetWidget,
  CardBody: BudgetCardBody,
});

export { BudgetScreen } from "./budget";
