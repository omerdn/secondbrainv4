/**
 * Add-on modules (PRD M1, ARCHITECTURE §13, T6.1.2). Each module lives in `./<name>` and is
 * registered here with `registerModule` from `@/lib/modules`; the app imports this file once,
 * from its root layout.
 */
import { registerModule } from "@/lib/modules";

import { BudgetCardBody, BudgetWidget } from "./budget";
import { BooksCardBody } from "./books";
import { SeriesCardBody } from "./series";

registerModule({
  key: "budget",
  label: (t) => t("budget.title"),
  href: "/budget",
  icon: "wallet-outline",
  HomeWidget: BudgetWidget,
  CardBody: BudgetCardBody,
});

registerModule({
  key: "series",
  label: (t) => t("series.title"),
  href: "/series",
  icon: "tv-outline",
  CardBody: SeriesCardBody,
});

registerModule({
  key: "books",
  label: (t) => t("books.title"),
  href: "/books",
  icon: "book-outline",
  CardBody: BooksCardBody,
});

export { BooksScreen } from "./books";
export { BudgetScreen } from "./budget";
export { SeriesScreen } from "./series";
