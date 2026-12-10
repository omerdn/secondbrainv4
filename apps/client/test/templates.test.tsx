import type { Template } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { i18n } from "@/lib/i18n";
import { bySource, canBeTemplate, isDay } from "@/features/templates/model";

import TemplatesRoute from "../app/(app)/templates";
import {
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const goal = (parts: Partial<Extract<Template["body"], { kind: "goal" }>> = {}) => ({
  kind: "goal" as const,
  duration_days: 29,
  tasks: [],
  routines: [],
  trackers: [],
  pages: [],
  ...parts,
});

const system: Template = {
  id: "s1",
  kind: "goal",
  title: "Proje",
  description: "Sayfalar",
  body: goal({ duration_days: 89, pages: ["Amaç", "Kapsam"] }),
  visibility: "public",
  source: "system",
  author: null,
  shared_with: [],
  package: null,
};

const mine: Template = {
  id: "m1",
  kind: "goal",
  title: "Taşınma",
  description: null,
  body: goal({
    tasks: [{ title: "Hazırlık", subtasks: ["Koli", "Nakliye"], start_day: 0, due_day: 14 }],
    routines: [
      {
        title: "Paketle",
        rrule: "FREQ=DAILY",
        daily_target: 1,
        reminder_times: [],
        completion_mode: "pool",
        start_day: 0,
      },
    ],
  }),
  visibility: "private",
  source: "mine",
  author: null,
  shared_with: [],
  package: null,
};

const friends: Template = {
  id: "f1",
  kind: "goal",
  title: "Su",
  description: null,
  body: goal({
    trackers: [
      {
        title: "Su",
        unit: "bardak",
        target_value: "8",
        period: { type: "day" },
        aggregation: "sum",
        direction: "increase",
        start_day: 0,
      },
    ],
  }),
  visibility: "friends",
  source: "friend",
  author: "Bora",
  shared_with: [],
  package: null,
};

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server() {
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, []),
    "GET /templates": () => json(200, [system, mine, friends]),
    "POST /templates/m1/use": () => json(201, { kind: "goal", item_id: "g9" }),
    "GET /friends": () =>
      json(200, [
        { user_id: "u2", display_name: "Ayşe", since: "2026-11-01T00:00:00Z" },
        { user_id: "u3", display_name: "Can", since: "2026-11-01T00:00:00Z" },
      ]),
    "PATCH /templates/m1": (call) => json(200, { ...mine, ...(call.body as object) }),
    "DELETE /templates/m1": () => new Response(null, { status: 204 }),
  });
}

const open = (s: ReturnType<typeof fakeServer>) =>
  renderApp(s.api, "/templates", {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/templates": TemplatesRoute },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("template model (T7.3.3)", () => {
  it("knows that only a goal becomes a template (ŞB1)", () => {
    expect(canBeTemplate("goal")).toBe(true);
    expect(canBeTemplate("task")).toBe(false);
    expect(canBeTemplate("page")).toBe(false);
    expect(canBeTemplate("module:books")).toBe(false);
  });

  it("groups by section in gallery order, one's shared ones apart (ŞB3)", () => {
    const sharedOne: Template = { ...mine, id: "m2", visibility: "selected", shared_with: ["u2"] };
    expect(bySource([friends, sharedOne, mine, system]).map((g) => g.source)).toEqual([
      "system",
      "mine",
      "shared",
      "friend",
    ]);
    expect(bySource([mine]).map((g) => g.source)).toEqual(["mine"]);
  });

  it("accepts only real days", () => {
    expect(isDay("2026-12-04")).toBe(true);
    expect(isDay("2026-02-30")).toBe(false);
    expect(isDay("4.12.2026")).toBe(false);
  });
});

describe("template gallery (T7.3.3)", () => {
  it("shows system, own and friends' templates with their structure", async () => {
    const s = server();
    await open(s);
    expect(await screen.findByText("Hazır şablonlar")).toBeTruthy();
    expect(screen.getByText("Şablonlarım")).toBeTruthy();
    expect(screen.getByText("Benimle paylaşılanlar")).toBeTruthy();
    // ŞB2: the goal's length and what it brings.
    expect(screen.getByText("90 günlük hedef · 2 sayfa")).toBeTruthy();
    expect(screen.getByText("30 günlük hedef · 1 görev · 1 rutin")).toBeTruthy();
    expect(screen.getByText("30 günlük hedef · 1 takip")).toBeTruthy();
    expect(screen.getByText("Bora paylaştı")).toBeTruthy();
  });

  it("searches on the server, with no kind filter (ŞB1)", async () => {
    const s = server();
    await open(s);
    await screen.findByText("Hazır şablonlar");
    expect(screen.queryByRole("button", { name: "Defter" })).toBeNull();
    await fireEvent.changeText(screen.getByLabelText("Şablonlarda ara"), "proje");
    await waitFor(() => {
      expect(s.calls.some((c) => c.path === "/templates?q=proje")).toBe(true);
    });
  });

  it("makes a goal from a template", async () => {
    const s = server();
    await open(s);
    await fireEvent.press(await screen.findByRole("button", { name: "Taşınma şablonunu kullan" }));
    await fireEvent.changeText(screen.getByLabelText("Başlangıç"), "01.13.2026");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(screen.getByText("Geçerli bir tarih yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Başlangıç"), "10.12.2026");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /templates/m1/use"]);
    });
    expect(s.calls.find((c) => c.method === "POST")?.body).toMatchObject({
      title: "Taşınma",
      start_date: "2026-12-10",
    });
  });

  it("shares one's own template with chosen friends and deletes it (ŞB3)", async () => {
    const s = server();
    await open(s);
    // Only one's own template can be shared.
    expect(await screen.findAllByRole("button", { name: /şablonunu paylaş$/ })).toHaveLength(1);
    await fireEvent.press(screen.getByRole("button", { name: "Taşınma şablonunu paylaş" }));
    expect(screen.getByRole("radio", { name: "Yalnız ben" })).toBeSelected();
    await fireEvent.press(screen.getByRole("radio", { name: "Seçtiğim arkadaşlar" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Kaydet" }));
    expect(screen.getByText("En az bir arkadaş seç.")).toBeTruthy();
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Ayşe" }));
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PATCH /templates/m1"]);
    });
    expect(s.calls.find((c) => c.method === "PATCH")?.body).toEqual({
      visibility: "selected",
      shared_with: ["u2"],
    });
    // Only one card (one's own) can be deleted, and only after confirming.
    expect(screen.getAllByRole("button", { name: "Sil" })).toHaveLength(1);
    await fireEvent.press(screen.getByRole("button", { name: "Sil" }));
    await fireEvent.press(screen.getByRole("button", { name: "Silmeyi onayla" }));
    await waitFor(() => {
      expect(writes(s.calls)).toContain("DELETE /templates/m1");
    });
  });
});
