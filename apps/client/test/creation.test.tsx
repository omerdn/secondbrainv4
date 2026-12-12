import type { Item, Task } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import {
  creationGoals,
  emptyExtras,
  extrasRequests,
  goalFilter,
  linkablePages,
  withInviteesOnPages,
} from "@/lib/creation";
import { i18n } from "@/lib/i18n";
import { firstInvalid, nextIndex, previousIndex } from "@/lib/wizard";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp, toSummary } from "./support/router";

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

const myPage = item("p1", "page", "Toplantı notu");
const theirPage = item("p2", "page", "Başkasının notu", {
  owner: { type: "user", user_id: "u9" },
});

const task: Task = {
  item: item("t1", "task", "Raporu yaz"),
  start_date: null,
  due_date: null,
  subtasks: [],
  tags: [],
  pages: [],
  member_ids: ["u1"],
};

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("wizard model (UX11)", () => {
  it("moves within the steps", () => {
    expect(nextIndex(0, 5)).toBe(1);
    expect(nextIndex(4, 5)).toBe(4);
    expect(previousIndex(0)).toBe(0);
    expect(previousIndex(3)).toBe(2);
  });

  it("finds the first step that still fails", () => {
    const steps = [
      { key: "a", title: "A", validate: () => true },
      { key: "b", title: "B", optional: true },
      { key: "c", title: "C", validate: () => false },
      { key: "d", title: "D" },
    ];
    expect(firstInvalid(steps)).toBe(2);
    expect(firstInvalid(steps, 1)).toBeNull();
  });
});

describe("creation extras (B1, V4, V7)", () => {
  it("offers only my live pages, matching the search", () => {
    const trashed = item("p3", "page", "Silinen", { deleted_at: at });
    const all = [myPage, theirPage, trashed, item("t9", "task", "Görev")];
    expect(linkablePages(all, "u1", "").map((p) => p.id)).toEqual(["p1"]);
    expect(linkablePages(all, "u1", "TOPLANTI").map((p) => p.id)).toEqual(["p1"]);
    expect(linkablePages(all, "u1", "yok")).toEqual([]);
  });

  it("previews every link and invitation together", () => {
    expect(extrasRequests("t1", emptyExtras("assignee"))).toEqual([]);
    expect(
      extrasRequests("t1", {
        pages: [{ id: "p1", title: "Toplantı notu" }],
        friendIds: ["u2"],
        role: "watcher",
        goal: null,
      }),
    ).toEqual([
      { action: "link", page_id: "p1", item_id: "t1" },
      { action: "add_member", item_id: "t1", user_id: "u2", role: "watcher" },
    ]);
  });
});

describe("one warning for pages and people chosen together (V7)", () => {
  it("adds the invited people to every chosen page", () => {
    const preview = {
      items: [{ item_id: "p1", kind: "page", title: "Not", new_viewers: ["u9"] }],
      people: [{ id: "u9", display_name: "Ekip üyesi" }],
    };
    const pages = [
      { id: "p1", title: "Not" },
      { id: "p2", title: "Plan" },
    ];
    expect(withInviteesOnPages(preview, pages, ["u3"])).toEqual({
      items: [
        { item_id: "p1", kind: "page", title: "Not", new_viewers: ["u3", "u9"] },
        { item_id: "p2", kind: "page", title: "Plan", new_viewers: ["u3"] },
      ],
      people: [
        { id: "u9", display_name: "Ekip üyesi" },
        { id: "u3", display_name: null },
      ],
    });
    expect(withInviteesOnPages(preview, pages, [])).toBe(preview);
  });
});

describe("step-by-step task creation (UX11)", () => {
  const pageWarning = {
    items: [{ item_id: "p1", kind: "page", title: "Toplantı notu", new_viewers: ["u3"] }],
    people: [{ id: "u3", display_name: null }],
  };
  const backend = (preview: "warn" | "quiet" | "linkQuiet" = "warn") =>
    fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": () => json(200, { items: [myPage, theirPage], next_cursor: null }),
      "GET /friends": () =>
        json(200, [
          { user_id: "u2", display_name: "Ayşe", since: at },
          { user_id: "u3", display_name: "Can", since: at },
        ]),
      "POST /tasks": () => json(201, task),
      "GET /tasks/t1": () => json(200, task),
      "POST /access/preview": (call) => {
        const action = (call.body as { action: string }).action;
        const quiet = preview === "quiet" || (preview === "linkQuiet" && action === "link");
        return json(200, quiet ? { items: [], people: [] } : pageWarning);
      },
      "PUT /items/p1/links/t1": () => json(200, {}),
      "POST /items/t1/invitations": () => json(201, {}),
    });
  const open = (server: ReturnType<typeof fakeServer>) =>
    renderApp(server.api, "/tasks", { tokenStore: memoryTokenStore("t") });

  it("goes step by step, keeps what was typed when going back, and skips the notes", async () => {
    const server = backend();
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    expect(screen.getByText("Adım 1 / 5")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getByText("Adım 2 / 5")).toBeTruthy();
    expect(screen.queryByLabelText("Başlık")).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Geri" }));
    expect(screen.getByLabelText("Başlık").props.value).toBe("Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    // Notes are optional; only my own pages are offered.
    expect(await screen.findByRole("checkbox", { name: "Toplantı notu" })).toBeTruthy();
    expect(screen.queryByRole("checkbox", { name: "Başkasının notu" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Atla" }));
    expect(screen.getByText("Adım 4 / 5")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "99.99.2026");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getByText("Adım 4 / 5")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    // The summary shows everything, editable in place.
    expect(screen.getByText("Adım 5 / 5")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu bitir");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await waitFor(() => {
      expect(server.calls.find((c) => c.method === "POST")?.body).toEqual({
        title: "Raporu bitir",
        subtasks: [{ title: "Taslak" }],
      });
    });
    // Nothing to share: no warning, no links, no invitations.
    expect(server.calls.some((c) => c.path === "/access/preview")).toBe(false);
  });

  it("sends the user back to a step that broke on the summary", async () => {
    const server = backend();
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "  ");
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(screen.getByText("Adım 1 / 5")).toBeTruthy();
    expect(screen.getByText("Bu alan gerekli.")).toBeTruthy();
    expect(server.calls.some((c) => c.method === "POST")).toBe(false);
  });

  it("links pages and invites friends after one warning, with derived keys (V7, UX13)", async () => {
    // Linking itself widens access here (e.g. a team task): one warning covers both.
    const server = backend();
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Toplantı notu" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(await screen.findByRole("radio", { name: "İzleyici" }));
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Can" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    // One warning for the page and the friend; nothing shared before approval.
    await screen.findByText("Paylaşımı onayla");
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Oluştur ve paylaş" })).toBeEnabled();
    });
    expect(screen.getByText("Sayfa · Toplantı notu")).toBeTruthy();
    const previews = server.calls.filter((c) => c.path === "/access/preview").map((c) => c.body);
    expect(previews).toEqual([
      { action: "link", page_id: "p1", item_id: "t1" },
      { action: "link", page_id: "p1", item_id: "t1" },
      { action: "add_member", item_id: "t1", user_id: "u3", role: "watcher" },
    ]);
    expect(server.calls.some((c) => c.method === "PUT")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur ve paylaş" }));
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
    const writes = server.calls.filter((c) => c.method !== "GET" && c.path !== "/access/preview");
    expect(writes.map((c) => `${c.method} ${c.path}`)).toEqual([
      "POST /tasks",
      "PUT /items/p1/links/t1",
      "POST /items/t1/invitations",
    ]);
    expect(writes[2]?.body).toEqual({ to_user: "u3", role: "watcher" });
    const keys = writes.map((c) => c.headers["Idempotency-Key"] ?? c.headers["idempotency-key"]);
    expect(keys[1]).toBe(`${keys[0]}-link-p1`);
    expect(keys[2]).toBe(`${keys[0]}-invite-u3`);
  });

  it("links first when that widens nothing, so the invitation's warning shows the pages", async () => {
    const server = backend("linkQuiet");
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Toplantı notu" }));
    await fireEvent.press(screen.getByRole("checkbox", { name: "Can" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await screen.findByText("Paylaşımı onayla");
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Oluştur ve paylaş" })).toBeEnabled();
    });
    // The page is linked before the invitation is previewed, so the server sees it.
    const order = server.calls
      .filter((c) => c.method !== "GET")
      .map((c) => `${c.method} ${c.path} ${(c.body as { action?: string } | null)?.action ?? ""}`);
    expect(order).toEqual([
      "POST /tasks ",
      "POST /access/preview link",
      "PUT /items/p1/links/t1 ",
      "POST /access/preview add_member",
    ]);
    expect(screen.getByText("Sayfa · Toplantı notu")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur ve paylaş" }));
    await waitFor(() => {
      expect(server.calls.filter((c) => c.path === "/items/t1/invitations")).toHaveLength(1);
    });
    expect(server.calls.filter((c) => c.method === "PUT")).toHaveLength(1);
  });

  it("keeps the task without sharing when the warning is cancelled", async () => {
    const server = backend();
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Ayşe" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await screen.findByText("Paylaşımı onayla");
    await fireEvent.press(screen.getByRole("button", { name: "Vazgeç" }));
    expect(await screen.findByText("Oluşturuldu; bağlantılar ve davetler eklenmedi.")).toBeTruthy();
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
    expect(server.calls.some((c) => c.path === "/items/t1/invitations")).toBe(false);
  });

  it("shares without asking when nobody gains access to anything else (T7.7.4)", async () => {
    const server = backend("quiet");
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Ayşe" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/items/t1/invitations")).toBe(true);
    });
    expect(screen.queryByText("Paylaşımı onayla")).toBeNull();
  });
});

describe("choosing a goal while creating (D12)", () => {
  const mine = item("g1", "goal", "Kitap yılı");
  const editable = item("g2", "goal", "Ortak koşu", { owner: { type: "user", user_id: "u9" } });
  const watched = item("g3", "goal", "İzlediğim", { owner: { type: "user", user_id: "u9" } });
  const ofTeam = item("g4", "goal", "Takım hedefi", { owner: { type: "team", team_id: "tm1" } });
  const nobody = { items: [], people: [] };
  const warning = {
    items: [{ item_id: "t1", kind: "task", title: "Raporu yaz", new_viewers: ["u3"] }],
    people: [{ id: "u3", display_name: "Can" }],
  };
  const backend = (preview: unknown, link: () => ReturnType<typeof json> = () => json(200, {})) =>
    fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": (call) =>
        json(200, {
          items: decodeURIComponent(call.path).includes("goal")
            ? [mine, editable, watched, ofTeam]
            : [],
          next_cursor: null,
        }),
      "GET /friends": () => json(200, []),
      "GET /access/items/g2/explanation": () =>
        json(200, { permissions: ["view", "edit"], reasons: [] }),
      "GET /access/items/g3/explanation": () => json(200, { permissions: ["view"], reasons: [] }),
      "POST /tasks": () => json(201, task),
      "GET /tasks/t1": () => json(200, task),
      "POST /access/preview": () => json(200, preview),
      "PUT /goals/g1/links/t1": link,
    });
  const fill = async (server: ReturnType<typeof fakeServer>) => {
    await renderApp(server.api, "/tasks", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Raporu yaz");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt adım 1"), "Taslak");
    await toSummary();
    const field = await screen.findByRole("combobox", { name: "Hedef (isteğe bağlı)" });
    await waitFor(() => {
      expect(field).toBeEnabled();
    });
    await fireEvent.press(field);
  };

  it("asks for open goals and keeps personal and team ones apart", () => {
    expect(goalFilter(null)).toEqual({ kinds: ["goal"], statuses: ["open"] });
    expect(goalFilter("tm1")).toEqual({ kinds: ["goal"], statuses: ["open"], team_ids: ["tm1"] });
    const ids = (list: Item[]) => list.map((goal) => goal.id);
    const all = [mine, editable, ofTeam, myPage];
    expect(ids(creationGoals(all, "u1", null).own)).toEqual(["g1"]);
    expect(ids(creationGoals(all, "u1", null).others)).toEqual(["g2"]);
    expect(ids(creationGoals(all, "u1", "tm1").own)).toEqual([]);
    expect(ids(creationGoals(all, "u1", "tm1").others)).toEqual(["g4"]);
  });

  it("offers only goals the caller may link to and links without asking when nobody joins", async () => {
    const server = backend(nobody);
    await fill(server);
    expect(await screen.findByRole("option", { name: "Ortak koşu" })).toBeTruthy();
    expect(screen.queryByRole("option", { name: "İzlediğim" })).toBeNull();
    expect(screen.queryByRole("option", { name: "Takım hedefi" })).toBeNull();
    await fireEvent.press(screen.getByRole("option", { name: "Kitap yılı" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
    const writes = server.calls.filter((c) => c.method !== "GET");
    expect(writes.map((c) => `${c.method} ${c.path}`)).toEqual([
      "POST /tasks",
      "POST /access/preview",
      "PUT /goals/g1/links/t1",
    ]);
    expect(writes[1]?.body).toEqual({ action: "goal_link", goal_id: "g1", item_id: "t1" });
    expect(screen.queryByText("Paylaşımı onayla")).toBeNull();
  });

  it("forgets a goal that does not fit the chosen team", async () => {
    const team = {
      id: "tm1",
      name: "Takım A",
      color: "#2f6b4f",
      logo_url: null,
      created_at: at,
      role: "owner",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": (call) =>
        json(200, {
          items: decodeURIComponent(call.path).includes("goal") ? [mine, ofTeam] : [],
          next_cursor: null,
        }),
      "GET /friends": () => json(200, []),
      "GET /teams": () => json(200, [team]),
      "GET /access/items/g4/explanation": () =>
        json(200, { permissions: ["view", "edit"], reasons: [] }),
    });
    await fill(server);
    await fireEvent.press(await screen.findByRole("option", { name: "Kitap yılı" }));
    expect(screen.getByText("Kitap yılı")).toBeTruthy();
    await fireEvent.press(await screen.findByRole("button", { name: "Takım A" }));
    expect(screen.queryByText("Kitap yılı")).toBeNull();
    await waitFor(() => {
      expect(screen.getByRole("combobox", { name: "Hedef (isteğe bağlı)" })).toBeEnabled();
    });
    await fireEvent.press(screen.getByRole("combobox", { name: "Hedef (isteğe bağlı)" }));
    expect(await screen.findByRole("option", { name: "Takım hedefi" })).toBeTruthy();
    expect(screen.queryByRole("option", { name: "Kitap yılı" })).toBeNull();
  });

  it("warns who will see the item first; declining keeps it without the goal (V7, D9)", async () => {
    const server = backend(warning);
    await fill(server);
    await fireEvent.press(await screen.findByRole("option", { name: "Kitap yılı" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await screen.findByText("Paylaşımı onayla");
    expect(await screen.findByText("Can")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Vazgeç" }));
    expect(await screen.findByText("Oluşturuldu; hedefe bağlanmadı.")).toBeTruthy();
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
    expect(server.calls.some((c) => c.method === "PUT")).toBe(false);
  });

  it("keeps the item and says so when the link fails", async () => {
    const server = backend(nobody, () => json(500, {}));
    await fill(server);
    await fireEvent.press(await screen.findByRole("option", { name: "Kitap yılı" }));
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByText("Oluşturuldu, ama hedefe bağlanamadı.")).toBeTruthy();
    expect(await screen.findByRole("header", { name: "Raporu yaz" })).toBeTruthy();
  });
});

describe("step-by-step routine creation (UX11)", () => {
  it("checks each step before going on and ends on an editable summary", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
    });
    await renderApp(server.api, "/routines", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni rutin" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getByText("Adım 1 / 6")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Su iç");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(screen.getByRole("radio", { name: "Haftalık" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    // A weekly plan needs a day; the plan's dates are on the same step as their checks.
    expect(screen.getByText("Adım 2 / 6")).toBeTruthy();
    expect(screen.getByLabelText("Başlangıç")).toBeTruthy();
    expect(screen.getByLabelText("Bitiş (isteğe bağlı)")).toBeTruthy();
    expect(screen.getByText("En az bir gün seç.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Pzt" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getByText("Adım 3 / 6")).toBeTruthy();
    await toSummary();
    expect(screen.getByText("Adım 6 / 6")).toBeTruthy();
    expect(screen.getByLabelText("Ad").props.value).toBe("Su iç");
    expect(screen.getByLabelText("Günlük hedef (kaç kez)")).toBeTruthy();
  });
});
