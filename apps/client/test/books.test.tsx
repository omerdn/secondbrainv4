import type { Book, BookKind, Item, ModuleState } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

// Registers the real modules, as the app's root layout does.
import "@/features/modules";
import { i18n } from "@/lib/i18n";

import BooksRoute from "../app/(app)/books";
import {
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-12-04T09:00:00Z";

const item = (id: string, title: string, kind: BookKind): Item => ({
  id,
  kind: kind === "course" ? "module:books-course" : "module:books",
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

const book = (id: string, title: string, kind: BookKind, total: string, mine?: string): Book => ({
  kind,
  tracker: {
    item: item(id, title, kind),
    unit: kind === "course" ? "ders" : "sayfa",
    target_value: total,
    period: { type: "total" },
    aggregation: "max",
    direction: "increase",
    owner_kind: "standalone",
    created_at: at,
    updated_at: at,
  },
  progress: {
    today: "2026-12-04",
    period_start: null,
    period_end: null,
    value: mine ?? null,
    target_value: total,
    remaining: String(Number(total) - Number(mine ?? 0)),
    exceeded_by: "0",
    over_limit: false,
    people: mine === undefined ? [] : [{ user_id: "u1", value: mine }],
  },
});

const novel = book("b1", "Suç ve Ceza", "book", "320", "120");
const course = book("c1", "Rust kursu", "course", "12");

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server(
  books: Book[],
  modules: ModuleState[] = [{ key: "books", enabled: true, available: true }],
) {
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, modules),
    "GET /books": () => json(200, books),
    "POST /books": () => json(201, course),
    "POST /trackers/b1/entries": () =>
      json(201, {
        id: "e1",
        tracker_id: "b1",
        user_id: "u1",
        value: "121",
        occurred_at: at,
        local_date: "2026-12-04",
        note: null,
        created_at: at,
      }),
  });
}

const open = (s: ReturnType<typeof fakeServer>) =>
  renderApp(s.api, "/books", {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/books": BooksRoute },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("books screen (M3)", () => {
  it("shows where the reader is and records the next page", async () => {
    const s = server([novel, course]);
    await open(s);
    expect(await screen.findByText("İlerleme: 120/320")).toBeTruthy();
    expect(screen.getByText("Henüz başlamadın (toplam 12)")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Suç ve Ceza: 121 olarak kaydet" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /trackers/b1/entries"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({ value: "121" });
  });

  it("adds a course with its lesson count", async () => {
    const s = server([]);
    await open(s);
    expect(await screen.findByText("Henüz kitap ya da kurs yok")).toBeTruthy();
    expect(screen.getByLabelText("Sayfa sayısı")).toBeTruthy();
    await fireEvent.press(screen.getByRole("radio", { name: "Kurs" }));
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Rust kursu");
    await fireEvent.changeText(screen.getByLabelText("Ders sayısı"), "0");
    await fireEvent.press(screen.getByRole("button", { name: "Ekle" }));
    expect(screen.getByText("1 ile 100.000 arasında bir sayı yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Ders sayısı"), "12");
    await fireEvent.press(screen.getByRole("button", { name: "Ekle" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /books"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Rust kursu",
      kind: "course",
      total: 12,
    });
  });

  it("is closed while the module is off", async () => {
    const s = server([novel], [{ key: "books", enabled: false, available: false }]);
    await open(s);
    expect(await screen.findByText("Bu modül kapalı")).toBeTruthy();
    expect(s.calls.some((call) => call.path === "/books")).toBe(false);
  });
});
