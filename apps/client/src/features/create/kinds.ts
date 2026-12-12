/** What "Yeni ekle" creates (PRD UX6, H7): each opens its own creation window. */
export const createKinds = ["task", "routine", "goal"] as const;
export type CreateKind = (typeof createKinds)[number];
