import type {
  BudgetCategory,
  BudgetOverview,
  Item,
  ModuleState,
  Subscription,
  Today,
  TrackerSummary,
} from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

// Registers the real modules, as the app's root layout does.
import "@/features/modules";
import { parseCategory, parseSubscription, spentShare } from "@/features/modules/budget/model";
import { normalizeMoney } from "@/lib/decimal";
import { i18n } from "@/lib/i18n";

import BudgetRoute from "../app/(app)/budget";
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

const item = (id: string, title: string): Item => ({
  id,
  kind: "module:budget",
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

const month = (value: string | null, limit: string, over = false): TrackerSummary => ({
  today: "2026-12-03",
  period_start: "2026-12-01",
  period_end: "2026-12-31",
  value,
  target_value: limit,
  remaining: over ? "0" : String(Number(limit) - Number(value ?? 0)),
  exceeded_by: over ? String(Number(value ?? 0) - Number(limit)) : "0",
  over_limit: over,
  people: [],
});

const category = (id: string, title: string, summary: TrackerSummary): BudgetCategory => ({
  tracker: {
    item: item(id, title),
    unit: "TL",
    target_value: summary.target_value,
    period: { type: "month" },
    aggregation: "sum",
    direction: "limit",
    owner_kind: "standalone",
    created_at: at,
    updated_at: at,
  },
  month: summary,
});

const full: BudgetOverview = {
  categories: [
    category("c2", "Eğlence", month("600", "500.5", true)),
    category("c1", "Market", month("1500.25", "3000")),
  ],
  total_limit: "3500.5",
  total_spent: "2100.25",
  total_remaining: "1400.25",
  over_limit: 1,
};

const none: BudgetOverview = {
  categories: [],
  total_limit: "0",
  total_spent: "0",
  total_remaining: "0",
  over_limit: 0,
};

const emptyToday: Today = {
  today: "2026-12-03",
  routines: [],
  overdue: [],
  upcoming: [],
  goals: [],
  forgotten: [],
  forgotten_days: 7,
  resume: [],
  session: null,
};

const on: ModuleState = { key: "budget", enabled: true, available: true };

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

const music: Subscription = {
  item: { ...item("s1", "Müzik"), kind: "module:budget-subscription" },
  amount: "59.99",
  every: "month",
  first_renewal: "2026-11-05",
  next_renewal: "2026-12-05",
  category_id: "c1",
  remind_days: 2,
};

function server(
  overview: BudgetOverview,
  modules: ModuleState[] = [on],
  subscriptions: Subscription[] = [],
) {
  return fakeServer({
    "GET /budget/subscriptions": () => json(200, subscriptions),
    "POST /budget/subscriptions": () => json(201, music),
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, modules),
    "GET /budget": () => json(200, overview),
    "GET /today": () => json(200, emptyToday),
    "POST /budget/categories": () => json(201, full.categories[1]),
    "POST /trackers/c1/entries": () =>
      json(201, {
        id: "e1",
        tracker_id: "c1",
        user_id: "u1",
        value: "120.5",
        occurred_at: at,
        local_date: "2026-12-03",
        note: null,
        created_at: at,
      }),
  });
}

const open = (s: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(s.api, url, {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/budget": BudgetRoute },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("budget categories (K2)", () => {
  it("need a name and a positive limit", () => {
    expect(parseCategory(" Market ", "2500,5", "tr")).toEqual({ name: "Market", limit: "2500.5" });
    expect(parseCategory(" ", "100", "tr")).toEqual({ field: "name", error: "required" });
    expect(parseCategory("Market", "0", "tr")).toEqual({ field: "limit", error: "positive" });
    expect(parseCategory("Market", "abc", "tr")).toEqual({
      field: "limit",
      error: "invalidNumber",
    });
  });

  it("read a Turkish thousands dot as grouping, not as decimals", () => {
    expect(normalizeMoney("2.500", "tr")).toBe("2500");
    expect(normalizeMoney("1.250,50", "tr")).toBe("1250.50");
    expect(normalizeMoney("2,5", "tr")).toBe("2.5");
    expect(normalizeMoney("2.5", "tr")).toBe("2.5");
    expect(normalizeMoney("2.500", "en")).toBe("2.500");
  });

  it("fill their bar up to the limit", () => {
    expect(spentShare("250", "1000")).toBe(0.25);
    expect(spentShare("1500", "1000")).toBe(1);
    expect(spentShare(null, "1000")).toBe(0);
  });
});

describe("budget screen (M2, K2)", () => {
  it("starts empty and adds a category", async () => {
    const s = server(none);
    await open(s, "/budget");
    expect(await screen.findByText("Henüz kategori yok")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Kategori ekle" }));
    expect(screen.getByText("Bir ad yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Kategori adı"), " Market ");
    await fireEvent.changeText(screen.getByLabelText("Aylık sınır (TL)"), "0");
    await fireEvent.press(screen.getByRole("button", { name: "Kategori ekle" }));
    expect(screen.getByText("Sınır sıfırdan büyük olmalı.")).toBeTruthy();
    expect(writes(s.calls)).toEqual([]);

    await fireEvent.changeText(screen.getByLabelText("Aylık sınır (TL)"), "2500,5");
    await fireEvent.press(screen.getByRole("button", { name: "Kategori ekle" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /budget/categories"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Market",
      monthly_limit: "2500.5",
    });
  });

  it("shows the month's spending, what is left and what went over", async () => {
    await open(server(full), "/budget");
    expect(await screen.findByText("2100,25 TL / 3500,5 TL")).toBeTruthy();
    expect(screen.getByText("Kalan: 1400,25 TL")).toBeTruthy();
    expect(screen.getByText("1 kategori sınırı aştı")).toBeTruthy();
    expect(screen.getByText("1500,25 TL / 3000 TL")).toBeTruthy();
    expect(screen.getByText("Kalan: 1499.75 TL".replace(".", ","))).toBeTruthy();
    expect(screen.getByText("Sınırı 99,5 TL aştın")).toBeTruthy();
  });

  it("adds spending to a category", async () => {
    const s = server(full);
    await open(s, "/budget");
    const amount = await screen.findByLabelText("Market için tutar (TL)");
    await fireEvent.changeText(amount, "-3");
    await fireEvent.press(screen.getByRole("button", { name: "Market kategorisine harcama ekle" }));
    expect(screen.getByText("Sıfırdan büyük bir tutar yaz.")).toBeTruthy();
    await fireEvent.changeText(amount, "120,5");
    await fireEvent.press(screen.getByRole("button", { name: "Market kategorisine harcama ekle" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /trackers/c1/entries"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({ value: "120.5" });
  });

  it("is closed while the module is off", async () => {
    const s = server(full, [{ key: "budget", enabled: false, available: false }]);
    await open(s, "/budget");
    expect(await screen.findByText("Bu modül kapalı")).toBeTruthy();
    expect(s.calls.some((call) => call.path === "/budget")).toBe(false);
  });

  it("shows the month on the home screen and in the menu", async () => {
    await open(server(full), "/");
    expect(await screen.findByRole("button", { name: "Bütçe" })).toBeTruthy();
    expect(screen.getByText("2100,25 TL / 3500,5 TL")).toBeTruthy();

    await open(server(full), "/more");
    expect(await screen.findByRole("link", { name: "Bütçe" })).toBeTruthy();
  });
});

describe("subscriptions (M2)", () => {
  it("need a name, a positive fee, a day and at most 30 reminder days", () => {
    const valid = { name: " Müzik ", amount: "59,99", firstRenewal: "2026-12-05", remindDays: "" };
    expect(parseSubscription(valid, "tr")).toEqual({
      name: "Müzik",
      amount: "59.99",
      firstRenewal: "2026-12-05",
      remindDays: undefined,
    });
    expect(parseSubscription({ ...valid, remindDays: "2" }, "tr")).toMatchObject({ remindDays: 2 });
    expect(parseSubscription({ ...valid, name: " " }, "tr")).toEqual({
      field: "name",
      error: "required",
    });
    expect(parseSubscription({ ...valid, amount: "0" }, "tr")).toEqual({
      field: "amount",
      error: "positive",
    });
    expect(parseSubscription({ ...valid, firstRenewal: "2026-02-30" }, "tr")).toEqual({
      field: "firstRenewal",
      error: "invalidDay",
    });
    for (const remindDays of ["31", "-1", "1,5"]) {
      expect(parseSubscription({ ...valid, remindDays }, "tr")).toEqual({
        field: "remindDays",
        error: "remind",
      });
    }
  });

  it("lists them with their next renewal and category", async () => {
    await open(server(full, [on], [music]), "/budget");
    expect(await screen.findByText("Müzik")).toBeTruthy();
    expect(screen.getByText("59,99 TL / ay")).toBeTruthy();
    expect(screen.getByText("Sonraki yenileme: 5 Aralık 2026")).toBeTruthy();
    expect(screen.getByText("Market kategorisine yazılır · 2 gün önce hatırlatılır")).toBeTruthy();
  });

  it("adds one to a chosen category", async () => {
    const s = server(full);
    await open(s, "/budget");
    expect(await screen.findByText(/Henüz abonelik yok/)).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Abonelik adı"), "Alan adı");
    await fireEvent.changeText(screen.getByLabelText("Ücret (TL)"), "300");
    await fireEvent.changeText(screen.getByLabelText("İlk yenileme (YYYY-AA-GG)"), "2027-02-11");
    await fireEvent.press(screen.getByRole("button", { name: "Abonelik ekle" }));
    expect(screen.getByText("Bir kategori seç.")).toBeTruthy();
    await fireEvent.changeText(
      screen.getByLabelText("Kaç gün önce hatırlatılsın (boş: hatırlatma yok)"),
      "31",
    );
    await fireEvent.press(screen.getByRole("button", { name: "Abonelik ekle" }));
    expect(screen.getByText("0 ile 30 arasında bir gün sayısı yaz ya da boş bırak.")).toBeTruthy();
    expect(writes(s.calls)).toEqual([]);

    await fireEvent.changeText(
      screen.getByLabelText("Kaç gün önce hatırlatılsın (boş: hatırlatma yok)"),
      "0",
    );
    await fireEvent.press(screen.getByRole("radio", { name: "Yıllık" }));
    await fireEvent.press(screen.getByRole("radio", { name: "Eğlence" }));
    await fireEvent.press(screen.getByRole("button", { name: "Abonelik ekle" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /budget/subscriptions"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Alan adı",
      amount: "300",
      every: "year",
      first_renewal: "2027-02-11",
      category_id: "c2",
      remind_days: 0,
    });
  });

  it("asks for a category first", async () => {
    await open(server(none), "/budget");
    expect(await screen.findByText("Abonelik eklemek için önce bir kategori ekle.")).toBeTruthy();
  });
});
