import type { Board, BoardCard } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import {
  applyMove,
  boardSummary,
  cardStepTarget,
  columnStepTarget,
  dueChip,
  endOfWeek,
  isLate,
  moveRequest,
  passesQuick,
  quickFilterBoard,
  pressOpensCard,
  toDndBoard,
} from "@/features/tasks/boardModel";
import { i18n } from "@/lib/i18n";

import {
  apiError,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

// The gesture layer needs native modules. Dragging itself is verified on web (ADR-0024); its
// decisions are pure functions tested in `dnd-board.test.ts`.
jest.mock("@/features/tasks/dragLayer", () => ({
  useDragOffset: () => ({ x: { value: 0 }, y: { value: 0 } }),
  useWebPointer: () => undefined,
  DragHandle: ({ children }: { children: unknown }) => children,
  DragOverlay: ({ children }: { children: unknown }) => children,
}));

const card = (id: string, title = id): BoardCard => ({
  task_id: id,
  title,
  start_date: null,
  due_date: null,
  subtasks_done: 0,
  subtasks_total: 1,
});

const board: Board = {
  columns: [
    {
      id: "inbox",
      name: "Inbox",
      is_inbox: true,
      color: null,
      cards: [card("a"), card("b"), card("c")],
    },
    { id: "doing", name: "Yapılıyor", is_inbox: false, color: null, cards: [card("d")] },
    { id: "done", name: "Bitti", is_inbox: false, color: null, cards: [] },
  ],
};

const titles = (next: Board, column: number) => next.columns[column]?.cards.map((c) => c.task_id);

const open = (server: ReturnType<typeof fakeServer>) =>
  renderApp(server.api, "/tasks", { tokenStore: memoryTokenStore("t") });

const routes = {
  "GET /me": () => json(200, user),
  "GET /board": () => json(200, board),
};

const mutations = (server: ReturnType<typeof fakeServer>) =>
  server.calls.filter((call) => call.method !== "GET");

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("board model (G6)", () => {
  it("maps the server board for the drag logic", () => {
    expect(toDndBoard(board)[0]).toEqual({
      id: "inbox",
      title: "Inbox",
      cardIds: ["a", "b", "c"],
    });
  });

  it("says which card a drop lands after", () => {
    expect(moveRequest(board, "c", { columnId: "inbox", index: 0 })).toEqual({
      column_id: "inbox",
    });
    expect(moveRequest(board, "a", { columnId: "inbox", index: 1 })).toEqual({
      column_id: "inbox",
      after_task_id: "b",
    });
    expect(moveRequest(board, "a", { columnId: "doing", index: 1 })).toEqual({
      column_id: "doing",
      after_task_id: "d",
    });
    expect(moveRequest(board, "a", { columnId: "done", index: 0 })).toEqual({
      column_id: "done",
    });
    expect(moveRequest(board, "x", { columnId: "done", index: 0 })).toBeNull();
  });

  it("shows the move before the server answers, keeping every card", () => {
    const next = applyMove(board, "a", { columnId: "doing", index: 0 });
    expect(titles(next, 0)).toEqual(["b", "c"]);
    expect(titles(next, 1)).toEqual(["a", "d"]);
  });

  it("keeps the inbox first when stepping columns", () => {
    const ids = ["inbox", "x", "y", "z"];
    expect(columnStepTarget(ids, 1, "left")).toBeNull();
    expect(columnStepTarget(ids, 2, "left")).toBe("inbox");
    expect(columnStepTarget(ids, 3, "left")).toBe("x");
    expect(columnStepTarget(ids, 1, "right")).toBe("y");
    expect(columnStepTarget(ids, 3, "right")).toBeNull();
    expect(columnStepTarget(ids, 0, "right")).toBeNull();
  });

  it("does not open a card from the click that ends a drag", () => {
    expect(pressOpensCard(false, null, 1_000)).toBe(true);
    expect(pressOpensCard(true, null, 1_000)).toBe(false);
    expect(pressOpensCard(false, 1_000, 1_100)).toBe(false);
    expect(pressOpensCard(false, 1_000, 1_350)).toBe(true);
  });

  it("steps a card within its column", () => {
    expect(cardStepTarget(board, "a", "up")).toBeNull();
    expect(cardStepTarget(board, "a", "down")).toEqual({ columnId: "inbox", index: 1 });
    expect(cardStepTarget(board, "c", "up")).toEqual({ columnId: "inbox", index: 1 });
    expect(cardStepTarget(board, "c", "down")).toBeNull();
    expect(cardStepTarget(board, "nope", "up")).toBeNull();
  });
});

/** G7 (T7.6.4): the column menu is a screen reader action on the card, not a visible button. */
async function openMoveMenu(title: string) {
  const card = await screen.findByRole("button", { name: `Görevi aç: ${title}` });
  await fireEvent(card, "accessibilityAction", { nativeEvent: { actionName: "move" } });
}

describe("quick filters (design: Görevler)", () => {
  const today = "2026-12-10"; // a Thursday
  const due = (id: string, day: string | null, done = 0): BoardCard => ({
    ...card(id),
    due_date: day,
    subtasks_done: done,
  });

  it("ends the week on Sunday", () => {
    expect(endOfWeek("2026-12-10")).toBe("2026-12-13");
    expect(endOfWeek("2026-12-13")).toBe("2026-12-13");
    expect(endOfWeek("2026-12-14")).toBe("2026-12-20");
    expect(endOfWeek("2026-12-31")).toBe("2027-01-03");
  });

  it("keeps cards by due day; only open, past-due tasks are left behind", () => {
    expect(passesQuick(due("a", today), "today", today)).toBe(true);
    expect(passesQuick(due("a", "2026-12-11"), "today", today)).toBe(false);
    expect(passesQuick(due("a", "2026-12-13"), "week", today)).toBe(true);
    expect(passesQuick(due("a", "2026-12-14"), "week", today)).toBe(false);
    expect(passesQuick(due("a", "2026-12-09"), "week", today)).toBe(false);
    expect(passesQuick(due("a", null), "week", today)).toBe(false);
    expect(isLate(due("a", "2026-12-09"), today)).toBe(true);
    expect(isLate(due("a", "2026-12-09", 1), today)).toBe(false);
    expect(isLate(due("a", null), today)).toBe(false);
    expect(passesQuick(due("a", null), "all", today)).toBe(true);
  });

  it("keeps every column and counts the board", () => {
    const dated: Board = {
      columns: [
        { ...board.columns[0]!, cards: [due("a", "2026-12-09"), due("b", today)] },
        { ...board.columns[1]!, cards: [due("d", null)] },
      ],
    };
    const late = quickFilterBoard(dated, "late", today);
    expect(late.columns.map((c) => c.cards.map((x) => x.task_id))).toEqual([["a"], []]);
    expect(quickFilterBoard(dated, "all", today)).toBe(dated);
    expect(boardSummary(dated, today)).toEqual({ total: 3, late: 1 });
  });

  it("says the due day the design's way", () => {
    expect(dueChip(null, today)).toEqual({ kind: "none" });
    expect(dueChip("2026-12-09", today)).toEqual({ kind: "yesterday", days: 1 });
    expect(dueChip("2026-12-07", today)).toEqual({ kind: "late", days: 3 });
    expect(dueChip(today, today)).toEqual({ kind: "today", days: 0 });
    expect(dueChip("2026-12-11", today)).toEqual({ kind: "tomorrow", days: 1 });
    expect(dueChip("2026-12-30", today)).toEqual({ kind: "date", day: 30, month: 12 });
  });
});

describe("kanban screen (G6)", () => {
  it("narrows the board with a quick filter and counts what is left behind", async () => {
    const yesterday = new Date(Date.now() - 86_400_000);
    const pad = (n: number) => String(n).padStart(2, "0");
    const day = `${String(yesterday.getFullYear())}-${pad(yesterday.getMonth() + 1)}-${pad(yesterday.getDate())}`;
    const dated: Board = {
      columns: [
        {
          ...board.columns[0]!,
          cards: [{ ...card("a", "Eski"), due_date: day }, card("b", "Tarihsiz")],
        },
      ],
    };
    const server = fakeServer({ ...routes, "GET /board": () => json(200, dated) });
    await open(server);
    expect(await screen.findByText("2 görev · 1 tanesi geride kaldı")).toBeTruthy();
    expect(screen.getByText("Dün")).toBeTruthy();
    expect(screen.getByText("Tarih yok")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Dünden kalanlar, 1" }));
    expect(screen.getByText("Eski")).toBeTruthy();
    expect(screen.queryByText("Tarihsiz")).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Tümü" }));
    expect(screen.getByText("Tarihsiz")).toBeTruthy();
  });

  it("shows the columns with the inbox first", async () => {
    await open(fakeServer(routes));
    expect(await screen.findByRole("header", { name: "Gelen kutusu (3)" })).toBeTruthy();
    expect(screen.getByRole("header", { name: "Yapılıyor (1)" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Görevi aç: a" })).toBeTruthy();
  });

  it("moves a card to another column without dragging", async () => {
    const moved = applyMove(board, "a", { columnId: "done", index: 0 });
    const server = fakeServer({ ...routes, "PUT /board/tasks/a": () => json(200, moved) });
    await open(server);
    await openMoveMenu("a");
    await fireEvent.press(await screen.findByRole("button", { name: "Bitti" }));
    await waitFor(() => {
      expect(mutations(server)[0]?.body).toEqual({ column_id: "done" });
    });
    expect(await screen.findByRole("header", { name: "Bitti (1)" })).toBeTruthy();
  });

  it("moves a card down one step", async () => {
    const moved = applyMove(board, "a", { columnId: "inbox", index: 1 });
    const server = fakeServer({ ...routes, "PUT /board/tasks/a": () => json(200, moved) });
    await open(server);
    await openMoveMenu("a");
    await fireEvent.press(await screen.findByRole("button", { name: "Aşağı" }));
    await waitFor(() => {
      expect(mutations(server)[0]?.body).toEqual({ column_id: "inbox", after_task_id: "b" });
    });
  });

  it("goes back to the real order when a move fails", async () => {
    const server = fakeServer({
      ...routes,
      "PUT /board/tasks/a": () => apiError(500, "internal"),
    });
    await open(server);
    await openMoveMenu("a");
    await fireEvent.press(await screen.findByRole("button", { name: "Bitti" }));
    expect(await screen.findByText("Değişiklik kaydedilemedi. Tekrar dene.")).toBeTruthy();
    expect(await screen.findByRole("header", { name: "Gelen kutusu (3)" })).toBeTruthy();
  });

  it("adds a column", async () => {
    const server = fakeServer({ ...routes, "POST /board/columns": () => json(201, board) });
    await open(server);
    expect(screen.queryByLabelText("Yeni sütun")).toBeNull();
    await fireEvent.press(await screen.findByRole("button", { name: "Sütun ekle" }));
    await fireEvent.changeText(screen.getByLabelText("Yeni sütun"), " Sonra ");
    await fireEvent.press(screen.getByRole("button", { name: "Sütun ekle" }));
    await waitFor(() => {
      expect(mutations(server)[0]?.body).toEqual({ name: "Sonra" });
    });
  });

  it("renames, colors, reorders and deletes a column from its header (G6a)", async () => {
    const server = fakeServer({
      ...routes,
      "PATCH /board/columns/done": () => json(200, board),
      "PATCH /board/columns/inbox": () => json(200, board),
      "DELETE /board/columns/done": () => new Response(null, { status: 204 }),
    });
    await open(server);
    await screen.findByRole("header", { name: "Gelen kutusu (3)" });
    // The inbox can only be colored: no rename, move or delete, and no options menu.
    expect(
      screen.queryByRole("button", { name: "Sütunun adını değiştir: Gelen kutusu" }),
    ).toBeNull();
    expect(screen.queryByRole("button", { name: "Sütunu sil: Gelen kutusu" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Sola taşı: Gelen kutusu" })).toBeNull();
    expect(screen.queryByRole("button", { name: /Düzenle/u })).toBeNull();

    // Pressing the name opens the field; Enter saves.
    await fireEvent.press(screen.getByRole("button", { name: "Sütunun adını değiştir: Bitti" }));
    const field = await screen.findByLabelText("Sütun adı");
    await fireEvent.changeText(field, " Tamam ");
    await fireEvent(field, "submitEditing");
    await waitFor(() => {
      expect(mutations(server)[0]?.body).toEqual({ name: "Tamam" });
    });

    await fireEvent.press(screen.getByRole("button", { name: "Sütun rengi: Bitti" }));
    await fireEvent.press(await screen.findByRole("radio", { name: "#22c55e" }));
    await waitFor(() => {
      expect(mutations(server)[1]?.body).toEqual({ color: "#22c55e" });
    });

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Sola taşı: Bitti" })).toBeEnabled();
    });
    expect(screen.getByRole("button", { name: "Sağa taşı: Bitti" })).toBeDisabled();
    await fireEvent.press(screen.getByRole("button", { name: "Sola taşı: Bitti" }));
    await waitFor(() => {
      expect(mutations(server)[2]?.body).toEqual({ after_column_id: "inbox" });
    });

    // Deleting asks first.
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Sütunu sil: Bitti" })).toBeEnabled();
    });
    await fireEvent.press(screen.getByRole("button", { name: "Sütunu sil: Bitti" }));
    expect(
      await screen.findByText("Bitti sütunu silinsin mi? Kartları gelen kutusuna taşınır."),
    ).toBeTruthy();
    expect(mutations(server)).toHaveLength(3);
    await fireEvent.press(screen.getByRole("button", { name: "Sütunu sil" }));
    await waitFor(() => {
      expect(mutations(server)[3]?.method).toBe("DELETE");
    });
  });

  it("colors the inbox and takes a color away", async () => {
    const colored: Board = {
      columns: board.columns.map((c) => (c.is_inbox ? { ...c, color: "#3b82f6" } : c)),
    };
    const server = fakeServer({
      ...routes,
      "GET /board": () => json(200, colored),
      "PATCH /board/columns/inbox": () => json(200, board),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Sütun rengi: Gelen kutusu" }));
    expect(await screen.findByRole("radio", { name: "#3b82f6" })).toBeChecked();
    await fireEvent.press(screen.getByRole("button", { name: "Renksiz" }));
    await waitFor(() => {
      expect(mutations(server)[0]?.body).toEqual({ color: "" });
    });
  });

  it("renders only part of a very long column", async () => {
    const long: Board = {
      columns: [
        {
          id: "inbox",
          name: "Inbox",
          is_inbox: true,
          color: null,
          cards: Array.from({ length: 200 }, (_, i) => card(`k${i}`)),
        },
      ],
    };
    await open(fakeServer({ ...routes, "GET /board": () => json(200, long) }));
    expect(await screen.findByRole("header", { name: "Gelen kutusu (200)" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Görevi aç: k0" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Görevi aç: k199" })).toBeNull();
    expect(screen.getAllByRole("button", { name: /^Görevi aç/ }).length).toBeLessThan(20);
  });

  it("offers a retry when the board fails to load", async () => {
    let fail = true;
    await open(
      fakeServer({
        "GET /me": () => json(200, user),
        "GET /board": () => (fail ? apiError(500, "internal") : json(200, board)),
      }),
    );
    const retry = await screen.findByRole("button", { name: "Tekrar dene" });
    fail = false;
    await fireEvent.press(retry);
    expect(await screen.findByRole("header", { name: "Gelen kutusu (3)" })).toBeTruthy();
  });
  it("opens on the board even from an old list link, with no visible move button (G7)", async () => {
    const server = fakeServer(routes);
    await renderApp(server.api, "/tasks?view=list", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByRole("button", { name: "Görevi aç: a" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Taşı: a" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Liste" })).toBeNull();
  });

  it("opens the column menu with the M key on a focused card (G7)", async () => {
    const server = fakeServer(routes);
    await renderApp(server.api, "/tasks", { tokenStore: memoryTokenStore("t") });
    const card = await screen.findByTestId("card-a");
    await fireEvent(card, "keyDown", { key: "m" });
    expect(await screen.findByText("Sütuna taşı")).toBeTruthy();
  });
});
