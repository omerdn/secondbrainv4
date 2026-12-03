import { useApi } from "@secondbrain/api-client/react";
import type { ShowKind } from "@secondbrain/api-types";
import { useMemo } from "react";

import { useSession } from "@/features/auth";
import { type ProgressModule, ProgressScreen } from "@/lib/modules/progress";

/** Query key of the series list. */
export const SERIES_KEY = ["series"] as const;

/** The most episodes a series can have (server: `MAX_EPISODES`). */
export const MAX_EPISODES = 10_000;

/** Series and films (PRD M3, AK5): progress by episode, friends' progress side by side. */
export function SeriesScreen() {
  const api = useApi();
  const { state } = useSession();
  const me = state.status === "signedIn" ? state.user.id : null;
  const module = useMemo<ProgressModule<ShowKind>>(
    () => ({
      ns: "series",
      kindLabel: (t, kind) => t(`series.kinds.${kind}`),
      totalLabel: (t, kind) => (kind === "film" ? "" : t("series.total.series")),
      queryKey: SERIES_KEY,
      kinds: [
        { key: "series", single: false },
        { key: "film", single: true },
      ],
      max: MAX_EPISODES,
      list: () => api.series.list(),
      create: ({ name, kind, total }, idempotencyKey) =>
        api.series.create(
          { name, kind, ...(total === undefined ? {} : { episodes: total }) },
          { idempotencyKey },
        ),
    }),
    [api],
  );
  return <ProgressScreen module={module} me={me} />;
}
