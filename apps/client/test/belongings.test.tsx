import type { Belonging, ModuleState } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

// Registers the real modules, as the app's root layout does.
import "@/features/modules";
import { byPlace, matching, parsePlace, places } from "@/features/modules/belongings/model";
import { i18n } from "@/lib/i18n";

import BelongingsRoute from "../app/(app)/belongings";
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

const thing = (id: string, title: string, place: string): Belonging => ({
  item: {
    id,
    kind: "module:belongings",
    title,
    description: place,
    owner: { type: "user", user_id: "u1" },
    created_by: "u1",
    created_at: at,
    updated_at: at,
    last_touched_at: at,
    archived_at: null,
    team_visibility: null,
    deleted_at: null,
  },
  place,
});

const all = [
  thing("b1", "Yedek anahtar", "Antre, dolap"),
  thing("b2", "Garanti belgeleri", "Yatak odası, çekmece"),
  thing("b3", "Pasaport", "Yatak odası, çekmece"),
];

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server(
  belongings: Belonging[],
  modules: ModuleState[] = [{ key: "belongings", enabled: true, available: true }],
) {
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /modules": () => json(200, modules),
    "GET /belongings": () => json(200, belongings),
    "POST /belongings": () => json(201, thing("b4", "Şemsiye", "Antre, dolap")),
    "PATCH /items/b3": () => json(200, thing("b3", "Pasaport", "Kasa").item),
  });
}

const open = (s: ReturnType<typeof fakeServer>) =>
  renderApp(s.api, "/belongings", {
    tokenStore: memoryTokenStore("t"),
    routes: { "(app)/belongings": BelongingsRoute },
  });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("belongings model (M3)", () => {
  it("groups by place, finds by name or place and lists the places", () => {
    expect(byPlace(all).map((g) => [g.place, g.things.length])).toEqual([
      ["Antre, dolap", 1],
      ["Yatak odası, çekmece", 2],
    ]);
    expect(matching(all, "PASA", "tr").map((b) => b.item.title)).toEqual(["Pasaport"]);
    expect(matching(all, "çekmece", "tr")).toHaveLength(2);
    expect(matching(all, " ", "tr")).toHaveLength(3);
    expect(places(all)).toEqual(["Antre, dolap", "Yatak odası, çekmece"]);
    expect(parsePlace("  Kasa ")).toEqual({ place: "Kasa" });
    expect(parsePlace(" ")).toEqual({ error: "required" });
    expect(parsePlace("ç".repeat(201))).toEqual({ error: "long" });
  });
});

describe("belongings screen (M3)", () => {
  it("lists things by place and filters them", async () => {
    await open(server(all));
    expect(await screen.findAllByText("Yatak odası, çekmece")).not.toHaveLength(0);
    expect(screen.getByText("Pasaport")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Eşya ara"), "anahtar");
    expect(screen.queryByText("Pasaport")).toBeNull();
    expect(screen.getByText("Yedek anahtar")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Eşya ara"), "bulunmaz");
    expect(screen.getByText("Aramana uyan eşya yok.")).toBeTruthy();
  });

  it("moves a thing to a new place", async () => {
    const s = server(all);
    await open(s);
    await fireEvent.press(await screen.findByRole("button", { name: "Pasaport eşyasını taşı" }));
    await fireEvent.press(
      screen.getByRole("button", { name: "Pasaport eşyasının yeni yerini kaydet" }),
    );
    expect(screen.getByText("Nerede olduğunu yaz.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Pasaport: yeni yeri"), " Kasa ");
    await fireEvent.press(
      screen.getByRole("button", { name: "Pasaport eşyasının yeni yerini kaydet" }),
    );
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PATCH /items/b3"]);
    });
    expect(s.calls.find((call) => call.method === "PATCH")?.body).toEqual({
      description: "Kasa",
    });
  });

  it("adds a thing, picking a known place", async () => {
    const s = server(all);
    await open(s);
    await fireEvent.changeText(await screen.findByLabelText("Ne"), "Şemsiye");
    await fireEvent.press(screen.getAllByRole("button", { name: "Yer: Antre, dolap" })[0]!);
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /belongings"]);
    });
    expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
      name: "Şemsiye",
      place: "Antre, dolap",
    });
  });

  it("is closed while the module is off", async () => {
    const s = server([], [{ key: "belongings", enabled: false, available: false }]);
    await open(s);
    expect(await screen.findByText("Bu modül kapalı")).toBeTruthy();
    expect(s.calls.some((call) => call.path === "/belongings")).toBe(false);
  });
});
