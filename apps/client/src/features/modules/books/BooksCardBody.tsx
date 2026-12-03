import type { Item } from "@secondbrain/api-types";

import { ProgressCardBody } from "@/lib/modules/progress";

/** A book's page or a course's lesson inside its item card (M3). */
export function BooksCardBody({ item }: { item: Item }) {
  return <ProgressCardBody item={item} ns="books" single={false} />;
}
