import { useApi } from "@secondbrain/api-client/react";
import type { BookKind } from "@secondbrain/api-types";
import { useMemo } from "react";

import { useSession } from "@/features/auth";
import { type ProgressModule, ProgressScreen } from "@/lib/modules/progress";

/** Query key of the books list. */
export const BOOKS_KEY = ["books"] as const;

/** The most pages or lessons (server: `MAX_PARTS`). */
export const MAX_PARTS = 100_000;

/** Books by page and courses by lesson (PRD M3), shared with friends side by side (AK5). */
export function BooksScreen() {
  const api = useApi();
  const { state } = useSession();
  const me = state.status === "signedIn" ? state.user.id : null;
  const module = useMemo<ProgressModule<BookKind>>(
    () => ({
      ns: "books",
      kindLabel: (t, kind) => t(`books.kinds.${kind}`),
      totalLabel: (t, kind) => t(`books.total.${kind}`),
      queryKey: BOOKS_KEY,
      kinds: [
        { key: "book", single: false },
        { key: "course", single: false },
      ],
      max: MAX_PARTS,
      list: () => api.books.list(),
      create: ({ name, kind, total }, idempotencyKey) =>
        api.books.create({ name, kind, total: total ?? 0 }, { idempotencyKey }),
    }),
    [api],
  );
  return <ProgressScreen module={module} me={me} />;
}
