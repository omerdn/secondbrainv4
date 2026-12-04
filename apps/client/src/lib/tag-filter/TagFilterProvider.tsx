import { useApi, useIdempotentMutation } from "@secondbrain/api-client/react";
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { parseSelection, pruneSelection } from "./model";
import { selectionStorage } from "./storage";

export interface TagFilter {
  /** Tags chosen in the top strip (E5). */
  selected: readonly string[];
  toggle: (tagId: string) => void;
  clear: () => void;
  /** Items to keep, or `null` when nothing is chosen (or the answer is not in yet). */
  ids: ReadonlySet<string> | null;
  /** The server listed only the first items (ADR-0027). */
  truncated: boolean;
  failed: boolean;
}

const OFF: TagFilter = {
  selected: [],
  toggle: () => undefined,
  clear: () => undefined,
  ids: null,
  truncated: false,
  failed: false,
};

const TagFilterContext = createContext<TagFilter>(OFF);

/** The app-wide tag filter; outside the signed-in shell it is always off. */
export function useTagFilter(): TagFilter {
  return useContext(TagFilterContext);
}

export const TAGGED_KEY = ["tags", "item-ids"] as const;

/**
 * Holds the top strip's choice for `userId`, remembered on this device (E7), and the ids of
 * the items it keeps (E6). Any successful change in the app may move an item in or out, so the
 * ids are refreshed after every mutation.
 */
export function TagFilterProvider({ userId, children }: { userId: string; children: ReactNode }) {
  const api = useApi();
  const client = useQueryClient();
  const [selected, setSelected] = useState<string[]>([]);
  const loaded = useRef<string | null>(null);

  useEffect(() => {
    let live = true;
    loaded.current = null;
    void selectionStorage.load(userId).then((raw) => {
      if (!live) return;
      setSelected(parseSelection(raw));
      loaded.current = userId;
    });
    return () => {
      live = false;
    };
  }, [userId]);

  useEffect(() => {
    if (loaded.current === userId) {
      void selectionStorage.save(userId, JSON.stringify(selected));
    }
  }, [selected, userId]);

  const tags = useQuery({ queryKey: ["tags"], queryFn: api.tags.list });
  useEffect(() => {
    if (tags.data === undefined) return;
    const visible = tags.data.map((tag) => tag.id);
    setSelected((current) => {
      const pruned = pruneSelection(current, visible);
      return pruned.length === current.length ? current : pruned;
    });
  }, [tags.data]);

  useEffect(
    () =>
      client.getMutationCache().subscribe((event) => {
        if (
          event.type === "updated" &&
          event.action.type === "success" &&
          event.mutation.options.meta?.tagUse !== true
        ) {
          void client.invalidateQueries({ queryKey: TAGGED_KEY });
        }
      }),
    [client],
  );

  const sorted = useMemo(() => [...selected].sort(), [selected]);
  const tagged = useQuery({
    queryKey: [...TAGGED_KEY, sorted],
    queryFn: () => api.tags.itemIds(sorted),
    enabled: sorted.length > 0,
    placeholderData: keepPreviousData,
  });

  // Choosing a tag counts as using it, for the "recently used first" strip (E5a, T7.6.12). The
  // strip keeps its order until the next fetch, so a chip does not jump away under the finger.
  const { mutate: markUsed } = useIdempotentMutation<void, string>(
    (tagId, idempotencyKey) => api.tags.markUsed(tagId, { idempotencyKey }),
    { meta: { tagUse: true } },
  );
  const latest = useRef(selected);
  latest.current = selected;
  const toggle = useCallback(
    (tagId: string) => {
      if (!latest.current.includes(tagId)) markUsed(tagId);
      setSelected((current) =>
        current.includes(tagId) ? current.filter((id) => id !== tagId) : [...current, tagId],
      );
    },
    [markUsed],
  );
  const clear = useCallback(() => {
    setSelected([]);
  }, []);

  const value = useMemo<TagFilter>(() => {
    const active = sorted.length > 0;
    return {
      selected,
      toggle,
      clear,
      ids: active && tagged.data !== undefined ? new Set(tagged.data.item_ids) : null,
      truncated: active && (tagged.data?.truncated ?? false),
      failed: active && tagged.isError,
    };
  }, [selected, sorted, toggle, clear, tagged.data, tagged.isError]);

  return <TagFilterContext.Provider value={value}>{children}</TagFilterContext.Provider>;
}
