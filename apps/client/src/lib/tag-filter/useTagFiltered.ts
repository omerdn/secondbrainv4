import { keepTagged } from "./model";
import { useTagFilter } from "./TagFilterProvider";

/** `list` narrowed by the top strip; unchanged while no tag is chosen (E6). */
export function useTagFiltered<T>(list: readonly T[] | undefined, idOf: (entry: T) => string): T[] {
  const { ids } = useTagFilter();
  return keepTagged(list ?? [], ids, idOf);
}
