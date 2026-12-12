/**
 * Marks a row or card as a stop for J and K (T7.8.16), with the item it opens. Spread it on the
 * pressable itself. Only the web reads it, as `data-nav-*` attributes.
 */
export function navItem(kind: string, id: string): object {
  return { dataSet: { navKind: kind, navId: id } };
}
