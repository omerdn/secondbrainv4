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

const system: Template = {
  id: "s1",
  kind: "notebook",
  title: "Proje defteri",
  description: "Sayfalar",
  body: { kind: "notebook", pages: ["Amaç", "Kapsam"] },
  visibility: "public",
  source: "system",
  author: null,
  package: null,
};

const mine: Template = {
  id: "m1",
  kind: "task",
  title: "Taşınma",
  description: null,
  body: { kind: "task", subtasks: ["Koli", "Nakliye", "Teslim"], duration_days: 14 },
  visibility: "private",
  source: "mine",
  author: null,
  package: null,
};

const friends: Template = {
  id: "f1",
  kind: "tracker",
  title: "Su",
  description: null,
  body: {
    kind: "tracker",
    unit: "bardak",
    target_value: "8",
    period: { type: "day" },
    aggregation: "sum",
    direction: "increase",
  },
  visibility: "friends",
  source: "friend",
  author: "Bora",
  package: null,
};

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server() {
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, []),
    "GET /templates": () => json(200, [system, mine, friends]),
    "POST /templates/m1/use": () => json(201, { kind: "task", item_id: "t9" }),
    "PATCH /templates/m1": () => json(200, { ...mine, visibility: "friends" }),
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
  it("knows which kinds can become a template", () => {
    expect(canBeTemplate("task")).toBe(true);
    expect(canBeTemplate("page")).toBe(false);
    expect(canBeTemplate("module:books")).toBe(false);
  });

  it("groups by source in gallery order", () => {
    expect(bySource([friends, mine, system]).map((g) => g.source)).toEqual([
      "system",
      "mine",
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
    expect(screen.getByText("Arkadaşlarımın şablonları")).toBeTruthy();
    expect(screen.getByText("2 sayfa")).toBeTruthy();
    expect(screen.getByText("3 alt görev · 14 gün")).toBeTruthy();
    expect(screen.getByText("Günlük 8 bardak")).toBeTruthy();
    expect(screen.getByText("Takip · Bora paylaştı")).toBeTruthy();
  });

  it("filters by kind and searches on the server", async () => {
    const s = server();
    await open(s);
    await screen.findByText("Hazır şablonlar");
    await fireEvent.press(screen.getByRole("button", { name: "Defter" }));
    await fireEvent.changeText(screen.getByLabelText("Şablonlarda ara"), "proje");
    await waitFor(() => {
      expect(s.calls.some((c) => c.path === "/templates?kind=notebook&q=proje")).toBe(true);
    });
  });

  it("makes an object from a template", async () => {
    const s = server();
    await open(s);
    await fireEvent.press(await screen.findByRole("button", { name: "Taşınma şablonunu kullan" }));
    await fireEvent.changeText(screen.getByLabelText("Başlangıç (YYYY-AA-GG)"), "2026-13-01");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(screen.getByText("Tarihi YYYY-AA-GG biçiminde yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Başlangıç (YYYY-AA-GG)"), "2026-12-10");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /templates/m1/use"]);
    });
    expect(s.calls.find((c) => c.method === "POST")?.body).toMatchObject({
      title: "Taşınma",
      start_date: "2026-12-10",
    });
  });

  it("shares and deletes one's own template only", async () => {
    const s = server();
    await open(s);
    await fireEvent.press(await screen.findByRole("button", { name: "Arkadaşlarla paylaş" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PATCH /templates/m1"]);
    });
    expect(s.calls.find((c) => c.method === "PATCH")?.body).toEqual({ visibility: "friends" });
    // Only one card (one's own) can be deleted, and only after confirming.
    expect(screen.getAllByRole("button", { name: "Sil" })).toHaveLength(1);
    await fireEvent.press(screen.getByRole("button", { name: "Sil" }));
    await fireEvent.press(screen.getByRole("button", { name: "Silmeyi onayla" }));
    await waitFor(() => {
      expect(writes(s.calls)).toContain("DELETE /templates/m1");
    });
  });
});
