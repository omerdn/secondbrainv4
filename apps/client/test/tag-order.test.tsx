import type { Tag } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { dropIndex, moveTag } from "@/features/tags/order";
import { i18n } from "@/lib/i18n";

import {
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-12-04T12:00:00Z";

const tag = (id: string, name: string): Tag => ({
  id,
  name,
  team_id: null,
  color: null,
  created_at: at,
  updated_at: at,
});

const tags = [tag("a", "İş"), tag("b", "Ev"), tag("c", "Spor")];

/** A server that keeps the person's own order, like `PUT /tags/order` does. */
const orderServer = () => {
  let list = [...tags];
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /tags": () => json(200, list),
    "PUT /tags/order": (call) => {
      const body = call.body as { tag_ids?: string[] };
      if (body.tag_ids !== undefined) {
        const ids = body.tag_ids;
        list = ids.flatMap((id) => list.filter((x) => x.id === id));
      }
      return json(200, { mode: "custom" });
    },
    "GET /tags/item-ids": () => json(200, { item_ids: [], truncated: false }),
  });
};

const open = (server: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(server.api, url, { tokenStore: memoryTokenStore("t") });

const writes = (calls: Call[]) =>
  calls
    .filter((call) => call.method !== "GET")
    .map((call) => ({ path: `${call.method} ${call.path}`, body: call.body }));

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("own tag order model (E5a, T7.6.12)", () => {
  it("moves one id and ignores moves out of range", () => {
    expect(moveTag(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    expect(moveTag(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
    expect(moveTag(["a", "b", "c"], 1, 1)).toEqual(["a", "b", "c"]);
    expect(moveTag(["a", "b", "c"], -1, 1)).toEqual(["a", "b", "c"]);
    expect(moveTag(["a", "b", "c"], 0, 3)).toEqual(["a", "b", "c"]);
  });

  it("drops a dragged row on the slot under its middle, inside the list", () => {
    expect(dropIndex(0, 10, 48, 3)).toBe(0);
    expect(dropIndex(0, 30, 48, 3)).toBe(1);
    expect(dropIndex(0, 500, 48, 3)).toBe(2);
    expect(dropIndex(2, -100, 48, 3)).toBe(0);
    expect(dropIndex(1, 60, 0, 3)).toBe(1);
    expect(dropIndex(0, 0, 48, 0)).toBe(0);
  });
});

describe("own tag order (E5a, T7.6.17)", () => {
  it("offers no order choice in Settings", async () => {
    const server = orderServer();
    await open(server, "/settings");
    expect(await screen.findByRole("radio", { name: "Türkçe" })).toBeTruthy();
    expect(screen.queryByText("Etiket şeridi sırası")).toBeNull();
    expect(screen.queryByRole("radio", { name: /Son kullanılanlar/ })).toBeNull();
    expect(server.calls.some((call) => call.path === "/tags/order")).toBe(false);
  });

  it("arranges the order on the Tags screen with the buttons", async () => {
    const server = orderServer();
    await open(server, "/tags");
    const up = await screen.findByRole("button", { name: "Ev etiketini yukarı taşı" });
    expect(
      screen.getByText("Şerit bu sırayı izler. Tutamaçtan sürükle ya da oklarla taşı."),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "İş etiketini yukarı taşı" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Spor etiketini aşağı taşı" })).toBeDisabled();
    expect(screen.getByLabelText("Ev etiketini sürükle")).toBeTruthy();
    await fireEvent.press(up);
    await waitFor(() => {
      expect(writes(server.calls)).toEqual([
        { path: "PUT /tags/order", body: { mode: "custom", tag_ids: ["b", "a", "c"] } },
      ]);
    });
    // Ev now leads: it can no longer go up.
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Ev etiketini yukarı taşı" })).toBeDisabled();
    });
  });

  it("does not reorder the strip when a tag is chosen", async () => {
    const server = orderServer();
    await open(server, "/tags");
    await fireEvent.press(await screen.findByRole("button", { name: "Spor etiketine göre süz" }));
    expect(screen.getByRole("button", { name: "Spor etiketine göre süz" })).toBeSelected();
    expect(writes(server.calls)).toEqual([]);
  });
});
