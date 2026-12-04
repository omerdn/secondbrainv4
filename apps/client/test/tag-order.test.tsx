import type { Tag, TagOrderMode } from "@secondbrain/api-types";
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

/** A server that keeps the order mode and the person's own order, like `/tags/order` does. */
const orderServer = (initial: TagOrderMode) => {
  let mode = initial;
  let list = [...tags];
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /tags": () => json(200, list),
    "GET /tags/order": () => json(200, { mode }),
    "PUT /tags/order": (call) => {
      const body = call.body as { mode: TagOrderMode; tag_ids?: string[] };
      mode = body.mode;
      if (body.tag_ids !== undefined) {
        const ids = body.tag_ids;
        list = ids.flatMap((id) => list.filter((x) => x.id === id));
      }
      return json(200, { mode });
    },
    "POST /tags/a/used": () => new Response(null, { status: 204 }),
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

describe("strip order preference (E5a, T7.6.12)", () => {
  it("is chosen in Settings and saved on the server", async () => {
    const server = orderServer("recent");
    await open(server, "/settings");
    const own = await screen.findByRole("radio", { name: "Kendi sıram" });
    expect(screen.getByRole("radio", { name: "Son kullanılanlar önde" })).toBeChecked();
    await fireEvent.press(own);
    await waitFor(() => {
      expect(screen.getByRole("radio", { name: "Kendi sıram" })).toBeChecked();
    });
    expect(writes(server.calls)).toEqual([{ path: "PUT /tags/order", body: { mode: "custom" } }]);
  });

  it("offers no reordering on the Tags screen while recent tags lead", async () => {
    const server = orderServer("recent");
    await open(server, "/tags");
    expect(await screen.findByText(/son kullandıkların önde/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Ev etiketini yukarı taşı" })).toBeNull();
  });

  it("arranges the own order on the Tags screen with the buttons", async () => {
    const server = orderServer("custom");
    await open(server, "/tags");
    const up = await screen.findByRole("button", { name: "Ev etiketini yukarı taşı" });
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

  it("tells the server a tag was used when it is chosen, not when it is let go", async () => {
    const server = orderServer("recent");
    await open(server, "/tags");
    const chip = await screen.findByRole("button", { name: "İş etiketine göre süz" });
    await fireEvent.press(chip);
    await fireEvent.press(screen.getByRole("button", { name: "İş etiketine göre süz" }));
    await waitFor(() => {
      expect(writes(server.calls).map((w) => w.path)).toEqual(["POST /tags/a/used"]);
    });
  });
});
