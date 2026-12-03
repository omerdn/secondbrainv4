import type { CalorieLimit, Item, ModuleState, TrackerSummary } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

// Registers the real modules, as the app's root layout does.
import "@/features/modules";
import { dayShare, parseKcal } from "@/features/modules/calories/model";
import { i18n } from "@/lib/i18n";

import CaloriesRoute from "../app/(app)/calories";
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

const item: Item = {
  id: "k1",
  kind: "module:calories",
  title: "Kalori",
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: null,
  team_visibility: null,
  deleted_at: null,
};

const day = (value: string, over = false): TrackerSummary => ({
  today: "2026-12-04",
  period_start: "2026-12-04",
  period_end: "2026-12-04",
  value,
  target_value: "2000",
  remaining: over ? "0" : String(2000 - Number(value)),
  exceeded_by: over ? String(Number(value) - 2000) : "0",
  over_limit: over,
  people: [],
});

const limit = (today: TrackerSummary): CalorieLimit => ({
  tracker: {
    item,
    unit: "kcal",
    target_value: "2000",
    period: { type: "day" },
    aggregation: "sum",
    direction: "limit",
    owner_kind: "standalone",
    created_at: at,
    updated_at: at,
  },
  today,
});

const entry = (id: string, value: string, note: string | null) => ({
  id,
  tracker_id: "k1",
  user_id: "u1",
  value,
  occurred_at: at,
  local_date: "2026-12-04",
  note,
  created_at: at,
});

const on: ModuleState = { key: "calories", enabled: true, available: true };

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server(limits: CalorieLimit[], modules: ModuleState[] = [on]) {
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, modules),
    "GET /calories": () => json(200, limits),
    "GET /trackers/k1/entries": () =>
      json(200, { items: [entry("e1", "600", "Kahvaltı")], next_cursor: null }),
    "POST /calories": () => json(201, limit(day("0"))),
    "POST /trackers/k1/entries": () => json(201, entry("e2", "450", "Öğle")),
  });
}

const open = (s: ReturnType<typeof fakeServer>) =>
  renderApp(s.api, "/calories", {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/calories": CaloriesRoute },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("calorie model (K2)", () => {
  it("takes whole kcal within the limit and fills the bar up to it", () => {
    expect(parseKcal(" 450 ", 20_000)).toBe(450);
    for (const raw of ["", "0", "20001", "4,5", "-3"]) expect(parseKcal(raw, 20_000)).toBeNull();
    expect(dayShare("500", "2000")).toBe(0.25);
    expect(dayShare("2500", "2000")).toBe(1);
    expect(dayShare(null, "2000")).toBe(0);
  });
});

describe("calories screen (M3, K2)", () => {
  it("shows today against the limit with the meals and adds one", async () => {
    const s = server([limit(day("600"))]);
    await open(s);
    expect(await screen.findByText("Bugün 600 / 2000 kcal")).toBeTruthy();
    expect(screen.getByText("Kalan: 1400 kcal")).toBeTruthy();
    expect(await screen.findByText("Kahvaltı")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Kalori: ne yedin"), " Öğle ");
    await fireEvent.changeText(screen.getByLabelText("Kalori: kcal"), "0");
    await fireEvent.press(screen.getByRole("button", { name: "Kalori için öğün ekle" }));
    expect(screen.getByText("Kalori için 1 ile 20.000 arasında bir sayı yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Kalori: kcal"), "450");
    await fireEvent.press(screen.getByRole("button", { name: "Kalori için öğün ekle" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /trackers/k1/entries"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      value: "450",
      note: "Öğle",
    });
  });

  it("says when the day went over", async () => {
    await open(server([limit(day("2300", true))]));
    expect(await screen.findByText("Sınırı 300 kcal aştın")).toBeTruthy();
  });

  it("starts with a form for the daily limit", async () => {
    const s = server([]);
    await open(s);
    expect(await screen.findByText("Henüz kalori sınırı yok")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Günlük sınır (kcal)"), "25000");
    await fireEvent.press(screen.getByRole("button", { name: "Sınırı kaydet" }));
    expect(screen.getByText("1 ile 20.000 arasında bir sayı yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Günlük sınır (kcal)"), "2000");
    await fireEvent.press(screen.getByRole("button", { name: "Sınırı kaydet" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /calories"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Kalori",
      daily_limit: 2000,
    });
  });

  it("is closed while the module is off", async () => {
    const s = server([], [{ key: "calories", enabled: false, available: false }]);
    await open(s);
    expect(await screen.findByText("Bu modül kapalı")).toBeTruthy();
    expect(s.calls.some((call) => call.path === "/calories")).toBe(false);
  });
});
