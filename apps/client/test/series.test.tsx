import type {
  Item,
  ItemMembers,
  ModuleState,
  Show,
  ShowKind,
  TrackerSummary,
} from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

// Registers the real modules, as the app's root layout does.
import "@/features/modules";
import { nextPart, parsePart, parseProgressItem } from "@/lib/modules/progress";
import { i18n } from "@/lib/i18n";

import SeriesRoute from "../app/(app)/series";
import {
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-12-03T09:00:00Z";

const item = (id: string, title: string, kind: ShowKind): Item => ({
  id,
  kind: kind === "film" ? "module:series-film" : "module:series",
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

const progress = (total: string, people: [string, string][]): TrackerSummary => {
  const best = Math.max(0, ...people.map(([, value]) => Number(value)));
  return {
    today: "2026-12-03",
    period_start: null,
    period_end: null,
    value: people.length === 0 ? null : String(best),
    target_value: total,
    remaining: String(Number(total) - best),
    exceeded_by: "0",
    over_limit: false,
    people: people.map(([user_id, value]) => ({ user_id, value })),
  };
};

const show = (
  id: string,
  title: string,
  kind: ShowKind,
  total: string,
  people: [string, string][] = [],
): Show => ({
  kind,
  tracker: {
    item: item(id, title, kind),
    unit: kind === "film" ? "film" : "bölüm",
    target_value: total,
    period: { type: "total" },
    aggregation: "max",
    direction: "increase",
    owner_kind: "standalone",
    created_at: at,
    updated_at: at,
  },
  progress: progress(total, people),
});

const shared = show("s1", "Ortak dizi", "series", "8", [
  ["u1", "3"],
  ["u2", "7"],
]);
const film = show("f1", "Arka Bahçe", "film", "1");

const members: ItemMembers = {
  members: [
    { user_id: "u1", display_name: "Ali", roles: ["owner"], via_goal: false },
    { user_id: "u2", display_name: "Ayşe", roles: ["assignee"], via_goal: false },
  ],
  pending: [],
  can_manage: true,
  synced_with: [],
};

const on: ModuleState = { key: "series", enabled: true, available: true };

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server(shows: Show[], modules: ModuleState[] = [on]) {
  const entry = (tracker: string) => () =>
    json(201, {
      id: "e1",
      tracker_id: tracker,
      user_id: "u1",
      value: "4",
      occurred_at: at,
      local_date: "2026-12-03",
      note: null,
      created_at: at,
    });
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, modules),
    "GET /series": () => json(200, shows),
    "GET /items/s1/members": () => json(200, members),
    "POST /series": () => json(201, film),
    "POST /trackers/s1/entries": entry("s1"),
    "POST /trackers/f1/entries": entry("f1"),
  });
}

const open = (s: ReturnType<typeof fakeServer>) =>
  renderApp(s.api, "/series", {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/series": SeriesRoute },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("progress model (M3)", () => {
  it("needs a name and, unless single, 1 to the most parts", () => {
    expect(parseProgressItem(" Dizi ", false, "10", 10_000)).toEqual({ name: "Dizi", total: 10 });
    expect(parseProgressItem("Film", true, "", 10_000)).toEqual({
      name: "Film",
      total: undefined,
    });
    expect(parseProgressItem(" ", true, "", 10_000)).toEqual({ field: "name", error: "required" });
    for (const total of ["", "0", "10001", "2,5"]) {
      expect(parseProgressItem("Dizi", false, total, 10_000)).toEqual({
        field: "total",
        error: "total",
      });
    }
  });

  it("records the next part from the reader's own, up to the last", () => {
    expect(nextPart(shared.progress, "u1")).toBe(4);
    expect(nextPart(shared.progress, "u3")).toBe(1);
    expect(nextPart(show("x", "X", "series", "3", [["u1", "3"]]).progress, "u1")).toBe(3);
    expect(parsePart("8", shared.progress)).toBe(8);
    expect(parsePart("9", shared.progress)).toBeNull();
    expect(parsePart("0", shared.progress)).toBeNull();
  });
});

describe("series screen (M3, AK5)", () => {
  it("shows a shared series' progress side by side", async () => {
    await open(server([shared, film]));
    expect(await screen.findByText("3/8. bölümdesin")).toBeTruthy();
    expect(await screen.findByLabelText("Ayşe: 7/8. bölüm")).toBeTruthy();
    expect(screen.getByLabelText("Sen: 3/8. bölüm")).toBeTruthy();
    expect(screen.getByText("Henüz izlenmedi")).toBeTruthy();
  });

  it("says when a series is not started or finished", async () => {
    await open(
      server([
        show("n1", "Yeni", "series", "4"),
        show("d1", "Biten", "series", "2", [["u1", "2"]]),
      ]),
    );
    expect(await screen.findByText("Henüz başlamadın (4 bölüm)")).toBeTruthy();
    expect(screen.getByText("Bitirdin (2 bölüm)")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Biten: 3. bölümü izledim" })).toBeNull();
  });

  it("records the next episode, a chosen one and a watched film", async () => {
    const s = server([shared, film]);
    await open(s);
    await fireEvent.press(
      await screen.findByRole("button", { name: "Ortak dizi: 4. bölümü izledim" }),
    );
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /trackers/s1/entries"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({ value: "4" });

    const field = screen.getByLabelText("Ortak dizi: kaçıncı bölümdesin");
    await fireEvent.changeText(field, "9");
    await fireEvent.press(screen.getByRole("button", { name: "Ortak dizi bölümünü kaydet" }));
    expect(screen.getByText("1 ile 8 arasında bir bölüm yaz.")).toBeTruthy();
    await fireEvent.changeText(field, "6");
    await fireEvent.press(screen.getByRole("button", { name: "Ortak dizi bölümünü kaydet" }));
    await fireEvent.press(screen.getByRole("button", { name: "Arka Bahçe filmini izledim" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual([
        "POST /trackers/s1/entries",
        "POST /trackers/s1/entries",
        "POST /trackers/f1/entries",
      ]);
    });
    const bodies = s.calls.filter((call) => call.method === "POST").map((call) => call.body);
    expect(bodies.slice(1)).toEqual([{ value: "6" }, { value: "1" }]);
  });

  it("adds a series or a film", async () => {
    const s = server([]);
    await open(s);
    expect(await screen.findByText("Henüz dizi ya da film yok")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Uzay Yolu");
    await fireEvent.press(screen.getByRole("button", { name: "Ekle" }));
    expect(screen.getByText("1 ile 10.000 arasında bir bölüm sayısı yaz.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("radio", { name: "Film" }));
    expect(screen.queryByLabelText("Bölüm sayısı")).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Ekle" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /series"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Uzay Yolu",
      kind: "film",
    });
  });

  it("is closed while the module is off", async () => {
    const s = server([shared], [{ key: "series", enabled: false, available: false }]);
    await open(s);
    expect(await screen.findByText("Bu modül kapalı")).toBeTruthy();
    expect(s.calls.some((call) => call.path === "/series")).toBe(false);
  });
});
