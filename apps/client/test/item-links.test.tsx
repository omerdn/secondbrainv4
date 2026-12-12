import type { Goal, Item, ItemLink } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { i18n } from "@/lib/i18n";
import { goalCandidates, ItemLinksCard, kindIcon, removableHere } from "@/lib/links";

import {
  apiError,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-12-06T09:00:00Z";

const item = (id: string, kind: string, title: string, over: Partial<Item> = {}): Item => ({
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
  ...over,
});

const link = (other: Item, direction: ItemLink["direction"] = "outgoing"): ItemLink => ({
  id: `l-${other.id}`,
  direction,
  item: other,
  created_at: at,
});

const task = item("t1", "task", "Rapor yaz");
const goalA = item("g1", "goal", "Kitap bitir");
const goalB = item("g2", "goal", "Koşu hedefi");
const page = item("p1", "page", "Notlar");

const goalOf = (goal: Item): Goal => ({
  item: goal,
  start_date: "2026-12-01",
  end_date: "2026-12-31",
  completed_at: null,
  links: [],
  pending_access: [],
});

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("linked objects model (UX12)", () => {
  it("names every kind with an icon of its own", () => {
    expect(kindIcon("task")).toBe("task");
    expect(kindIcon("page")).toBe("page");
    expect(kindIcon("module:budget")).toBe("module");
  });

  it("offers live goals that are not linked yet, matching the search", () => {
    const archived = item("g3", "goal", "Eski", { archived_at: at });
    const trashed = item("g4", "goal", "Silinen", { deleted_at: at });
    const all = [goalA, goalB, archived, trashed, task];
    expect(goalCandidates(all, [link(goalA)], "").map((g) => g.id)).toEqual(["g2"]);
    expect(goalCandidates(all, [], " KOŞU ").map((g) => g.id)).toEqual(["g2"]);
  });

  it("removes only the item's own goal links here", () => {
    expect(removableHere("task", link(goalA))).toBe(true);
    expect(removableHere("routine", link(goalA))).toBe(true);
    expect(removableHere("task", link(page, "incoming"))).toBe(false);
    expect(removableHere("goal", link(task, "incoming"))).toBe(false);
  });
});

function LinksRoute() {
  return <ItemLinksCard itemId="t1" kind="task" />;
}

function GoalLinksRoute() {
  return <ItemLinksCard itemId="g1" kind="goal" />;
}

describe("linked objects box (UX12, V9)", () => {
  const noWarning = () => json(200, { items: [], people: [] });
  const backend = (
    permissions: string[],
    initial: ItemLink[],
    preview: () => Response | Promise<Response> = noWarning,
  ) => {
    let links = initial;
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /access/items/t1/explanation": () =>
        json(200, { permissions, reasons: [{ kind: "owner" }] }),
      "GET /items/t1/links": () => json(200, links),
      "GET /items/g1/links": () => json(200, [link(task, "incoming"), link(page, "incoming")]),
      "GET /access/items/g1/explanation": () =>
        json(200, { permissions: ["view", "edit", "link"], reasons: [{ kind: "owner" }] }),
      "GET /items/filter": () => json(200, { items: [goalA, goalB], next_cursor: null }),
      "POST /access/preview": preview,
      "PUT /goals/g2/links/t1": () => {
        links = [...links, link(goalB)];
        return json(200, goalOf(goalB));
      },
      "DELETE /goals/g1/links/t1": () => {
        links = links.filter((l) => l.item.id !== "g1");
        return json(200, goalOf(goalA));
      },
    });
    return server;
  };
  const open = (server: ReturnType<typeof fakeServer>, path = "/links") =>
    renderApp(server.api, path, {
      tokenStore: memoryTokenStore("t"),
      routes: { "(app)/links": LinksRoute, "(app)/goal-links": GoalLinksRoute },
    });

  it("lists only what the server returns, by kind and name, and opens it", async () => {
    // V9: the server leaves out links whose other end the viewer cannot see; the box adds none.
    const server = backend(["view"], [link(goalA), link(page, "incoming")]);
    await open(server);
    expect(await screen.findByText("Bağlı")).toBeTruthy();
    expect(await screen.findByRole("button", { name: "Hedef: Kitap bitir" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Sayfa: Notlar" })).toBeTruthy();
    expect(screen.getAllByRole("button", { name: /^(Hedef|Sayfa|Görev): / })).toHaveLength(2);
    // Seeing the task is enough to try a goal (D8, K2); removing a link needs LINK.
    expect(screen.getByRole("button", { name: "Hedefe bağla" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Kitap bitir bağlantısını kaldır" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Hedef: Kitap bitir" }));
    await waitFor(() => {
      expect(screen).toHaveSearchParams({ detail: "goal:g1" });
    });
  });

  it("says when nothing is linked", async () => {
    await open(backend(["view"], []));
    expect(await screen.findByText("Bağlı nesne yok.")).toBeTruthy();
  });

  it("links to a goal and removes its own goal link, with idempotency keys", async () => {
    const server = backend(["view", "edit", "link"], [link(goalA), link(page, "incoming")]);
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Hedefe bağla" }));
    // An already linked goal is not offered again.
    expect(await screen.findByRole("button", { name: "Koşu hedefi hedefine bağla" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Kitap bitir hedefine bağla" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Koşu hedefi hedefine bağla" }));
    expect(await screen.findByRole("button", { name: "Hedef: Koşu hedefi" })).toBeTruthy();
    // A page's link to the task is removed from the page (V7), not here.
    expect(screen.queryByRole("button", { name: "Notlar bağlantısını kaldır" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Kitap bitir bağlantısını kaldır" }));
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Hedef: Kitap bitir" })).toBeNull();
    });
    const writes = server.calls.filter(
      (call) => call.method !== "GET" && call.path !== "/access/preview",
    );
    expect(writes.map((call) => `${call.method} ${call.path}`)).toEqual([
      "PUT /goals/g2/links/t1",
      "DELETE /goals/g1/links/t1",
    ]);
    for (const call of writes) {
      expect(call.headers["Idempotency-Key"] ?? call.headers["idempotency-key"]).toBeTruthy();
    }
  });

  it("says next to the goal why it refuses the task, and links nothing (D8, UX2)", async () => {
    const server = backend(["view"], [], () =>
      apiError(422, "validation_failed", [
        { field: "item_id", code: "members_differ", message: "" },
      ]),
    );
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Hedefe bağla" }));
    await fireEvent.press(
      await screen.findByRole("button", { name: "Koşu hedefi hedefine bağla" }),
    );
    expect(await screen.findByText(/Nesnenin üyeleri hedefin üyeleriyle aynı olmalı/)).toBeTruthy();
    // The picker stays open on the refused goal; nothing was written.
    expect(screen.getByRole("button", { name: "Koşu hedefi hedefine bağla" })).toBeTruthy();
    expect(server.calls.filter((c) => c.method === "PUT")).toEqual([]);
    expect(server.calls.find((c) => c.path === "/access/preview")?.body).toEqual({
      action: "goal_link",
      goal_id: "g2",
      item_id: "t1",
    });
  });

  it("warns who will see the task through the goal before linking (D9, V7)", async () => {
    const server = backend(["view", "edit", "link"], [], () =>
      json(200, {
        items: [{ item_id: "t1", kind: "task", title: "Rapor yaz", new_viewers: ["u2"] }],
        people: [{ id: "u2", display_name: "Ayşe" }],
      }),
    );
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Hedefe bağla" }));
    await fireEvent.press(
      await screen.findByRole("button", { name: "Koşu hedefi hedefine bağla" }),
    );
    expect(await screen.findByText("Ayşe")).toBeTruthy();
    expect(server.calls.filter((c) => c.method === "PUT")).toEqual([]);
    await fireEvent.press(await screen.findByRole("button", { name: "Bağla" }));
    expect(await screen.findByRole("button", { name: "Hedef: Koşu hedefi" })).toBeTruthy();
    expect(server.calls.filter((c) => c.method === "PUT").map((c) => c.path)).toEqual([
      "/goals/g2/links/t1",
    ]);
  });

  it("only lists a goal's links; they are edited in the goal itself", async () => {
    const server = backend(["view"], []);
    await open(server, "/goal-links");
    expect(await screen.findByRole("button", { name: "Görev: Rapor yaz" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Sayfa: Notlar" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Hedefe bağla" })).toBeNull();
    expect(screen.queryByRole("button", { name: /bağlantısını kaldır$/ })).toBeNull();
  });
});

describe("gear after the move (UX5)", () => {
  it("keeps only what is left behind the gear of a goal", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /goals/g1": () => json(200, goalOf(goalA)),
      "GET /goals/g1/progress": () => json(200, { actual: 0, items: [] }),
      "GET /items/g1": () => json(200, goalA),
      "GET /items/g1/tags": () => json(200, []),
      "GET /items/g1/links": () => json(200, [link(task, "incoming")]),
      "GET /items/g1/members": () => json(200, { members: [], pending: [] }),
      "GET /access/items/g1/explanation": () =>
        json(200, { permissions: ["view"], reasons: [{ kind: "owner" }] }),
    });
    await renderApp(server.api, "/goals/g1", { tokenStore: memoryTokenStore("t") });
    // The linked box is on the detail itself.
    expect(await screen.findByRole("button", { name: "Görev: Rapor yaz" })).toBeTruthy();
    await fireEvent.press(await screen.findByRole("button", { name: "Ayarlar" }));
    expect(await screen.findByText("Rollerin")).toBeTruthy();
    expect(screen.queryByText("Etiketlerin")).toBeNull();
    expect(screen.queryByText("Bağlantılar")).toBeNull();
  });
});
