import type { Item } from "@secondbrain/api-types";

import { ProgressCardBody } from "@/lib/modules/progress";

/** A series' or film's furthest point inside its item card (M3). */
export function SeriesCardBody({ item }: { item: Item }) {
  return <ProgressCardBody item={item} ns="series" single={item.kind === "module:series-film"} />;
}
