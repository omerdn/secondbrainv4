import type { Board, BoardCard, MoveBoardTaskRequest } from "@secondbrain/api-types";

import { type Board as DndBoard, type DropTarget, moveCard } from "@/lib/dnd/board";

/** The server board in the shape the drag-and-drop logic works on. */
export function toDndBoard(board: Board): DndBoard {
  return board.columns.map((column) => ({
    id: column.id,
    title: column.name,
    cardIds: column.cards.map((card) => card.task_id),
  }));
}

/** The request for a card dropped at `target`: the server is told which card it lands after. */
export function moveRequest(
  board: Board,
  taskId: string,
  target: DropTarget,
): MoveBoardTaskRequest | null {
  const moved = moveCard(toDndBoard(board), taskId, target);
  const column = moved.find((c) => c.id === target.columnId);
  const at = column?.cardIds.indexOf(taskId) ?? -1;
  if (column === undefined || at === -1) {
    return null;
  }
  const after = column.cardIds[at - 1];
  return after === undefined
    ? { column_id: column.id }
    : { column_id: column.id, after_task_id: after };
}

/** The board as it will look after the move, shown until the server answers. */
export function applyMove(board: Board, taskId: string, target: DropTarget): Board {
  const cards = new Map<string, BoardCard>(
    board.columns.flatMap((column) => column.cards.map((card) => [card.task_id, card] as const)),
  );
  const moved = moveCard(toDndBoard(board), taskId, target);
  return {
    columns: board.columns.map((column) => {
      const ids = moved.find((c) => c.id === column.id)?.cardIds ?? [];
      return {
        ...column,
        cards: ids.flatMap((id) => {
          const card = cards.get(id);
          return card === undefined ? [] : [card];
        }),
      };
    }),
  };
}

/**
 * The column to place column `index` after when moving it one step. The inbox stays first, so
 * `null` means the move is not possible.
 */
export function columnStepTarget(
  columnIds: readonly string[],
  index: number,
  direction: "left" | "right",
): string | null {
  if (index < 1 || index >= columnIds.length) {
    return null;
  }
  const after = direction === "left" ? index - 2 : index + 1;
  return after < 0 ? null : (columnIds[after] ?? null);
}

/** The target that moves a card one step within its column; `null` at either end. */
export function cardStepTarget(
  board: Board,
  taskId: string,
  direction: "up" | "down",
): DropTarget | null {
  const column = board.columns.find((c) => c.cards.some((card) => card.task_id === taskId));
  if (column === undefined) {
    return null;
  }
  const at = column.cards.findIndex((card) => card.task_id === taskId);
  const index = direction === "up" ? at - 1 : at + 1;
  return index < 0 || index >= column.cards.length ? null : { columnId: column.id, index };
}

/** How long after a drop a press on a card still belongs to the drag. */
export const DROP_CLICK_MS = 350;

/**
 * Whether a press should open the card. Releasing the mouse after a drag also fires a click on
 * the card, which must not navigate away from the board.
 */
export function pressOpensCard(dragging: boolean, lastDropAt: number | null, now: number): boolean {
  return !dragging && (lastDropAt === null || now - lastDropAt >= DROP_CLICK_MS);
}

/** The board with only the cards in `ids`; columns stay (E6). With no filter, the board itself. */
export function filterBoard(board: Board, ids: ReadonlySet<string> | null): Board {
  if (ids === null) return board;
  return keepCards(board, (card) => ids.has(card.task_id));
}

/** The board's quick filters (design: Görevler), worked out on the client. */
export type QuickFilter = "all" | "today" | "week" | "late";

export const QUICK_FILTERS: readonly QuickFilter[] = ["all", "today", "week", "late"];

/** A task is left behind when its due day has passed and a step is still open. */
export function isLate(card: BoardCard, today: string): boolean {
  return (
    card.due_date !== null && card.due_date < today && card.subtasks_done < card.subtasks_total
  );
}

/** The Sunday that ends the week of `day` (weeks run Monday to Sunday); `YYYY-MM-DD`. */
export function endOfWeek(day: string): string {
  const date = new Date(`${day}T00:00:00Z`);
  const weekday = date.getUTCDay(); // 0 = Sunday
  date.setUTCDate(date.getUTCDate() + (weekday === 0 ? 0 : 7 - weekday));
  return date.toISOString().slice(0, 10);
}

/**
 * Whether a card passes a quick filter: "Bugün" is due today, "Bu hafta" due from today to
 * Sunday, "Dünden kalanlar" past due with a step open.
 */
export function passesQuick(card: BoardCard, filter: QuickFilter, today: string): boolean {
  const due = card.due_date;
  switch (filter) {
    case "all":
      return true;
    case "today":
      return due === today;
    case "week":
      return due !== null && due >= today && due <= endOfWeek(today);
    case "late":
      return isLate(card, today);
  }
}

/** The board narrowed by a quick filter; columns stay, so moves still land where they should. */
export function quickFilterBoard(board: Board, filter: QuickFilter, today: string): Board {
  if (filter === "all") return board;
  return keepCards(board, (card) => passesQuick(card, filter, today));
}

/** How many tasks the board holds and how many of them are left behind (the page's subtitle). */
export function boardSummary(board: Board, today: string): { total: number; late: number } {
  const cards = board.columns.flatMap((column) => column.cards);
  return { total: cards.length, late: cards.filter((card) => isLate(card, today)).length };
}

function keepCards(board: Board, keep: (card: BoardCard) => boolean): Board {
  return {
    columns: board.columns.map((column) => ({ ...column, cards: column.cards.filter(keep) })),
  };
}

/** What a card's due chip says (design: Görevler): "Dün", "Bugün", "30 Ara" or "Tarih yok". */
export type DueChip =
  | { kind: "none" }
  | { kind: "yesterday" | "today" | "tomorrow" | "late"; days: number }
  | { kind: "date"; day: number; month: number };

export function dueChip(due: string | null, today: string): DueChip {
  if (due === null) return { kind: "none" };
  const days = Math.round(
    (Date.parse(`${due}T00:00:00Z`) - Date.parse(`${today}T00:00:00Z`)) / 86_400_000,
  );
  if (days === -1) return { kind: "yesterday", days: 1 };
  if (days < -1) return { kind: "late", days: -days };
  if (days === 0) return { kind: "today", days: 0 };
  if (days === 1) return { kind: "tomorrow", days: 1 };
  const [, month, day] = due.split("-").map(Number) as [number, number, number];
  return { kind: "date", day, month };
}
