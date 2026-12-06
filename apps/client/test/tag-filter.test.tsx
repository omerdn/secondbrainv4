import type { Board, Calendar, Item, Tag, Today } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";
import { useWindowDimensions } from "react-native";

import { filterCalendar } from "@/features/calendar/model";
import { filterBoard } from "@/features/tasks/boardModel";
import { filterToday } from "@/features/today/model";
import { i18n } from "@/lib/i18n";
import { keepTagged, parseSelection, pruneSelection } from "@/lib/tag-filter";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

jest.mock("react-native/Libraries/Utilities/useWindowDimensions", () => ({
  __esModule: true,
  default: jest.fn(),
}));

const setWidth = (width: number) => {
  jest.mocked(useWindowDimensions).mockReturnValue({ width, height: 900, scale: 2, fontScale: 1 });
};

const mockSaved = new Map<string, string>();
jest.mock("@/lib/tag-filter/storage", () => ({
  selectionStorage: {
    load: (userId: string) => Promise.resolve(mockSaved.get(userId) ?? null),
    save: (userId: string, value: string) => {
      mockSaved.set(userId, value);
      return Promise.resolve();
    },
  },
}));

const at = "2026-12-01T12:00:00Z";

const tag = (id: string, name: string): Tag => ({
  id,
  name,
  team_id: null,
  color: null,
  created_at: at,
  updated_at: at,
});

const item = (id: string, kind: string, title: string): Item => ({
  id,
  kind,
  title,
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: null,
  team_visibility: null,
  deleted_at: null,
});

const open = (server: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(server.api, url, { tokenStore: memoryTokenStore("t") });

const taggedCalls = (server: ReturnType<typeof fakeServer>) =>
  server.calls.filter((call) => call.path.startsWith("/tags/item-ids")).map((call) => call.path);

beforeEach(async () => {
  setWidth(750);
  mockSaved.clear();
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("tag filter model (E6, E7)", () => {
  it("reads a mockSaved choice defensively and drops tags that are gone", () => {
    expect(parseSelection(null)).toEqual([]);
    expect(parseSelection("nope")).toEqual([]);
    expect(parseSelection('{"a":1}')).toEqual([]);
    expect(parseSelection('["a", 2, "b"]')).toEqual(["a", "b"]);
    expect(pruneSelection(["a", "gone", "b"], ["b", "a", "c"])).toEqual(["a", "b"]);
  });

  it("keeps everything without a filter and only matches with one", () => {
    const list = [{ id: "1" }, { id: "2" }];
    expect(keepTagged(list, null, (x) => x.id)).toEqual(list);
    expect(keepTagged(list, new Set(["2"]), (x) => x.id)).toEqual([{ id: "2" }]);
  });

  it("narrows every list of Today but keeps the session glance", () => {
    const r = item("r", "routine", "R");
    const t = item("t", "task", "T");
    const today = {
      today: "2026-12-01",
      routines: [{ item: r }],
      overdue: [{ item: t, due_date: "2026-11-30", done: 0, total: 1 }],
      upcoming: [],
      goals: [],
      forgotten: [r, t],
      forgotten_days: 7,
      resume: [{ item: t, line: null }],
      session: null,
    } as unknown as Today;
    expect(filterToday(today, null)).toBe(today);
    const only = filterToday(today, new Set(["r"]));
    expect(only.routines).toHaveLength(1);
    expect(only.overdue).toEqual([]);
    expect(only.forgotten).toEqual([r]);
    expect(only.resume).toEqual([]);
  });

  it("narrows the calendar and the board", () => {
    const calendar = {
      from: "2026-12-01",
      to: "2026-12-31",
      tasks: [{ item: item("t", "task", "T"), start_date: null, due_date: "2026-12-02" }],
      routines: [{ item: item("r", "routine", "R"), timezone: "UTC", dates: [] }],
      goals: [],
    } as unknown as Calendar;
    expect(filterCalendar(calendar, null)).toBe(calendar);
    const narrowed = filterCalendar(calendar, new Set(["t"]));
    expect(narrowed.tasks).toHaveLength(1);
    expect(narrowed.routines).toEqual([]);

    const card = (id: string) => ({
      task_id: id,
      title: id,
      start_date: null,
      due_date: null,
      subtasks_done: 0,
      subtasks_total: 1,
    });
    const board: Board = {
      columns: [
        { id: "c", name: "Gelen", is_inbox: true, color: null, cards: [card("a"), card("b")] },
      ],
    };
    expect(filterBoard(board, null)).toBe(board);
    expect(filterBoard(board, new Set(["b"])).columns[0]?.cards.map((c) => c.task_id)).toEqual([
      "b",
    ]);
  });
});

describe("top tag strip (E5–E7, T7.5.5)", () => {
  const routines = [item("r1", "routine", "Kitap oku"), item("r2", "routine", "Koş")];
  const routes = {
    "GET /me": () => json(200, user),
    "GET /tags": () => json(200, [tag("a", "İş"), tag("b", "Ev")]),
    "GET /items/filter": () => json(200, { items: routines, next_cursor: null }),
    "GET /tags/item-ids": () => json(200, { item_ids: ["r1"], truncated: false }),
  };

  it("narrows a screen to items with any chosen tag and clears again", async () => {
    const server = fakeServer(routes);
    await open(server, "/routines");
    expect(await screen.findByRole("button", { name: "Rutin: Koş" })).toBeTruthy();

    await fireEvent.press(screen.getByRole("button", { name: "İş etiketine göre süz" }));
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Rutin: Koş" })).toBeNull();
    });
    expect(screen.getByRole("button", { name: "Rutin: Kitap oku" })).toBeTruthy();
    expect(taggedCalls(server)).toContain("/tags/item-ids?tag_ids=a");

    await fireEvent.press(screen.getByRole("button", { name: "Temizle" }));
    expect(await screen.findByRole("button", { name: "Rutin: Koş" })).toBeTruthy();
  });

  it("explains a screen with nothing under the chosen tags", async () => {
    const server = fakeServer({
      ...routes,
      "GET /tags/item-ids": () => json(200, { item_ids: [], truncated: false }),
    });
    await open(server, "/routines");
    await fireEvent.press(await screen.findByRole("button", { name: "Ev etiketine göre süz" }));
    expect(await screen.findByText("Seçili etiketlerde burada nesne yok")).toBeTruthy();
  });

  it("remembers the choice per user and drops tags that are gone (E7)", async () => {
    mockSaved.set("u1", JSON.stringify(["a", "gone"]));
    const server = fakeServer(routes);
    await open(server, "/routines");
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Rutin: Koş" })).toBeNull();
    });
    await waitFor(() => {
      expect(mockSaved.get("u1")).toBe(JSON.stringify(["a"]));
    });
    expect(taggedCalls(server).at(-1)).toBe("/tags/item-ids?tag_ids=a");
  });

  it("is hidden while the user has no tags", async () => {
    const server = fakeServer({ ...routes, "GET /tags": () => json(200, []) });
    await open(server, "/routines");
    expect(await screen.findByRole("button", { name: "Rutin: Koş" })).toBeTruthy();
    expect(screen.queryByTestId("tag-strip")).toBeNull();
  });

  it("floats on the top bar on wide screens; arrows page through overflow (E5, T7.6.9)", async () => {
    setWidth(1280);
    const many = Array.from({ length: 12 }, (_, i) => tag(`t${i}`, `Etiket ${i}`));
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /tags": () => json(200, many),
      "GET /routines": () => json(200, []),
    });
    await open(server, "/routines");
    expect(await screen.findByTestId("tag-strip-box")).toBeTruthy();
    // Everything fits: no arrows, no fades.
    expect(screen.queryByRole("button", { name: "Sonraki etiketler" })).toBeNull();

    // The tags are wider than the box: arrows appear, the start one off.
    const scroller = screen.getByTestId("tag-strip-scroll");
    await fireEvent(scroller, "layout", { nativeEvent: { layout: { width: 300, height: 40 } } });
    await fireEvent(scroller, "contentSizeChange", 900, 40);
    const previous = screen.getByRole("button", { name: "Önceki etiketler" });
    const next = screen.getByRole("button", { name: "Sonraki etiketler" });
    expect(previous).toBeDisabled();
    expect(next).toBeEnabled();
    expect(
      screen.getByTestId("tag-strip-fade-right", { includeHiddenElements: true }),
    ).toBeTruthy();
    expect(screen.queryByTestId("tag-strip-fade-left", { includeHiddenElements: true })).toBeNull();

    // Two pages reach the end (240 px each, 600 px of overflow): the end arrow turns off.
    await fireEvent.press(next);
    expect(screen.getByRole("button", { name: "Önceki etiketler" })).toBeEnabled();
    expect(screen.getByTestId("tag-strip-fade-left", { includeHiddenElements: true })).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Sonraki etiketler" }));
    await fireEvent.press(screen.getByRole("button", { name: "Sonraki etiketler" }));
    expect(screen.getByRole("button", { name: "Sonraki etiketler" })).toBeDisabled();
    expect(
      screen.queryByTestId("tag-strip-fade-right", { includeHiddenElements: true }),
    ).toBeNull();

    // Choosing still filters the app (E6).
    await fireEvent.press(screen.getByRole("button", { name: "Etiket 3 etiketine göre süz" }));
    await waitFor(() => {
      expect(taggedCalls(server)).toEqual(["/tags/item-ids?tag_ids=t3"]);
    });
  });
});
