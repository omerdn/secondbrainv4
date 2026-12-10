import type { Friend, Item, ItemMembers } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { canTransfer, invitable, rolesFor } from "@/features/items/members";
import { i18n } from "@/lib/i18n";

import {
  apiError,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-11-27T09:00:00Z";
const task = (owner: string): Item => ({
  id: "t1",
  kind: "task",
  title: "Ortak liste",
  description: null,
  owner: { type: "user", user_id: owner },
  created_by: owner,
  created_at: at,
  updated_at: at,
  last_touched_at: at,
  archived_at: null,
  team_visibility: null,
  deleted_at: null,
});
const friends: Friend[] = [
  { user_id: "u2", display_name: "Ayşe", since: at },
  { user_id: "u3", display_name: "Can", since: at },
  { user_id: "u4", display_name: "Deniz", since: at },
];

/** A fake item backend whose members follow the screen. */
const backend = (initialOwner: string, initial: ItemMembers, emptyPreview = false) => {
  let members = initial;
  let owner = initialOwner;
  const server = fakeServer({
    "GET /me": () => json(200, user),
    "GET /items/t1": () => json(200, task(owner)),
    // N5: the member becomes the owner and the old owner its assignee.
    "PUT /items/t1/owner": (call) => {
      const to = (call.body as { user_id: string }).user_id;
      const from = owner;
      owner = to;
      members = {
        ...members,
        can_manage: false,
        synced_with: [],
        members: members.members.map((m) =>
          m.user_id === to
            ? { ...m, roles: ["owner"] }
            : m.user_id === from
              ? { ...m, roles: ["assignee"] }
              : m,
        ),
      };
      return json(204);
    },
    "GET /access/items/t1/explanation": () =>
      json(200, { permissions: ["view"], reasons: [{ kind: "owner" }] }),
    "GET /items/t1/tags": () => json(200, []),
    "GET /items/t1/links": () => json(200, []),
    "GET /items/t1/members": () => json(200, members),
    "GET /friends": () => json(200, friends),
    "POST /access/preview": () =>
      json(200, {
        items: emptyPreview
          ? []
          : [{ item_id: "p1", kind: "page", title: "Plan", new_viewers: ["u3"] }],
        people: [{ id: "u3", display_name: null }],
      }),
    "POST /items/t1/invitations": (call) => {
      const body = call.body as { to_user: string; role: "assignee" | "watcher" };
      members = {
        ...members,
        pending: [
          ...members.pending,
          {
            invitation_id: `inv-${body.to_user}`,
            user_id: body.to_user,
            display_name: friends.find((f) => f.user_id === body.to_user)?.display_name ?? "",
            role: body.role,
          },
        ],
      };
      return json(201, {});
    },
    "DELETE /items/t1/members/u2": () => {
      members = { ...members, members: members.members.filter((m) => m.user_id !== "u2") };
      return json(204);
    },
    "DELETE /items/t1/members/u1": () => {
      members = { ...members, members: members.members.filter((m) => m.user_id !== "u1") };
      return json(204);
    },
  });
  return server;
};

const owned: ItemMembers = {
  members: [
    { user_id: "u1", display_name: "Ali", roles: ["owner"], via_goal: false },
    { user_id: "u2", display_name: "Ayşe", roles: ["assignee"], via_goal: false },
  ],
  pending: [],
  can_manage: true,
  synced_with: [],
};

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("member rules", () => {
  it("offers the roles the server allows and only friends not already in", () => {
    expect(rolesFor("task")).toEqual(["assignee", "watcher"]);
    expect(rolesFor("notebook")).toEqual(["editor", "viewer"]);
    expect(rolesFor("page")).toEqual(["editor", "viewer"]);
    expect(invitable(friends, owned).map((f) => f.user_id)).toEqual(["u3", "u4"]);
  });
});

describe("ownership transfer rules (N5)", () => {
  it("lets only the owner hand over their own personal item of a listed kind", () => {
    expect(canTransfer(task("u1"), "u1")).toBe(true);
    expect(canTransfer(task("u1"), "u2")).toBe(false);
    expect(canTransfer(task("u1"), null)).toBe(false);
    for (const kind of ["routine", "goal", "tracker", "notebook"]) {
      expect(canTransfer({ ...task("u1"), kind }, "u1")).toBe(true);
    }
    expect(canTransfer({ ...task("u1"), kind: "page" }, "u1")).toBe(false);
    expect(canTransfer({ ...task("u1"), kind: "module:budget" }, "u1")).toBe(false);
    expect(canTransfer({ ...task("u1"), deleted_at: at }, "u1")).toBe(false);
    expect(canTransfer({ ...task("u1"), owner: { type: "team", team_id: "tm1" } }, "u1")).toBe(
      false,
    );
  });
});

describe("member management (N2, V5, V7)", () => {
  it("keeps people behind the person icon and settings behind the gear (UX1, T7.6.6)", async () => {
    const server = backend("u1", owned);
    await renderApp(server.api, "/items/t1", { tokenStore: memoryTokenStore("t") });
    // One member besides the owner: the count is in the label and on the badge.
    const people = await screen.findByRole("button", { name: "Kişiler ve paylaşım, 1 üye" });
    expect(screen.getByTestId("icon-button-badge", { includeHiddenElements: true })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Ayarlar, etiketler ve bağlantılar" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Etiketler, bağlantılar ve üyeler" })).toBeNull();
    // Members are not in the body until the person icon opens them.
    expect(screen.queryByRole("button", { name: "Üye ekle" })).toBeNull();
    await fireEvent.press(people);
    expect(await screen.findByRole("button", { name: "Üye ekle" })).toBeTruthy();
  });

  it("warns that members change together on a routine linked to trackers (R14)", async () => {
    const server = backend("u1", {
      ...owned,
      synced_with: [{ id: "k1", kind: "tracker", title: "Mesafe" }],
    });
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    expect(
      await screen.findByText(
        "Üyeler birlikte değişir: burada eklenen veya çıkarılan kişi Mesafe için de eklenir veya çıkarılır.",
      ),
    ).toBeTruthy();
  });

  it("invites a friend only after the access preview is confirmed", async () => {
    const server = backend("u1", owned);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    expect(await screen.findByText("Ali (sen)")).toBeTruthy();
    expect(screen.getByText("Sorumlu")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Üye ekle" }));
    await fireEvent.press(await screen.findByRole("radio", { name: "İzleyici" }));
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Can" }));
    await fireEvent.press(screen.getByRole("button", { name: "Davet et (1)" }));
    // The preview names the person the screen picked; nothing is sent before confirming.
    expect(await screen.findByText("Can")).toBeTruthy();
    expect(server.calls.some((c) => c.path === "/items/t1/invitations")).toBe(false);
    expect(server.calls.find((c) => c.path === "/access/preview")?.body).toEqual({
      action: "add_member",
      item_id: "t1",
      user_id: "u3",
      role: "watcher",
    });
    await fireEvent.press(screen.getByRole("button", { name: "Davet et" }));
    expect(await screen.findByText("Davet bekliyor · İzleyici")).toBeTruthy();
    expect(server.calls.find((c) => c.path === "/items/t1/invitations")?.body).toEqual({
      to_user: "u3",
      role: "watcher",
    });
  });

  it("invites without asking when nothing else would be shared (T7.7.4)", async () => {
    const server = backend("u1", owned, true);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Üye ekle" }));
    await fireEvent.press(await screen.findByRole("radio", { name: "İzleyici" }));
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Can" }));
    await fireEvent.press(screen.getByRole("button", { name: "Davet et (1)" }));
    expect(await screen.findByText("Davet bekliyor · İzleyici")).toBeTruthy();
    expect(screen.queryByText("Paylaşımı onayla")).toBeNull();
  });

  it("does not invite when the preview is cancelled", async () => {
    const server = backend("u1", owned);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Üye ekle" }));
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Can" }));
    await fireEvent.press(screen.getByRole("button", { name: "Davet et (1)" }));
    await screen.findByText("Can");
    await fireEvent.press(screen.getByRole("button", { name: "Vazgeç" }));
    await waitFor(() => {
      expect(screen.queryByText("Paylaşımı onayla")).toBeNull();
    });
    expect(server.calls.some((c) => c.path === "/items/t1/invitations")).toBe(false);
  });

  it("searches, picks several friends and invites them after one warning (UX13)", async () => {
    const server = backend("u1", owned);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Üye ekle" }));
    // Members are not offered; the search narrows the list.
    expect(screen.queryByRole("checkbox", { name: "Ayşe" })).toBeNull();
    await fireEvent.changeText(screen.getByLabelText("Arkadaşlarında ara"), " den ");
    expect(screen.queryByRole("checkbox", { name: "Can" })).toBeNull();
    await fireEvent.press(screen.getByRole("checkbox", { name: "Deniz" }));
    await fireEvent.changeText(screen.getByLabelText("Arkadaşlarında ara"), "");
    await fireEvent.press(screen.getByRole("checkbox", { name: "Can" }));
    expect(screen.getByRole("checkbox", { name: "Can", checked: true })).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Davet et (2)" }));
    // One dialog for both, after a preview per person.
    await screen.findByText("Paylaşımı onayla");
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Davet et" })).toBeEnabled();
    });
    const previews = server.calls.filter((c) => c.path === "/access/preview");
    expect(previews.map((c) => (c.body as { user_id: string }).user_id).sort()).toEqual([
      "u3",
      "u4",
    ]);
    expect(server.calls.some((c) => c.path === "/items/t1/invitations")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Davet et" }));
    expect(await screen.findByText("Deniz")).toBeTruthy();
    await waitFor(() => {
      expect(screen.getAllByText("Davet bekliyor · Sorumlu")).toHaveLength(2);
    });
    const invites = server.calls.filter((c) => c.path === "/items/t1/invitations");
    expect(invites.map((c) => (c.body as { to_user: string }).to_user).sort()).toEqual([
      "u3",
      "u4",
    ]);
    const keys = invites.map((c) => c.headers["Idempotency-Key"] ?? c.headers["idempotency-key"]);
    expect(new Set(keys).size).toBe(2);
  });

  it("lets the owner remove a member", async () => {
    const server = backend("u1", owned);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Ayşe kişisini çıkar" }));
    await waitFor(() => {
      expect(screen.queryByText("Ayşe")).toBeNull();
    });
  });

  it("hands the item to a member after one confirmation (N5)", async () => {
    const server = backend("u1", owned);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    await fireEvent.press(await screen.findByRole("button", { name: "Ayşe kişisini sahibi yap" }));
    expect(await screen.findByText("Sahipliği devret")).toBeTruthy();
    expect(
      screen.getByText(
        '"Ortak liste" nesnesinin sahibi Ayşe olacak. Onayı beklenmez; kendisine bildirim gider.',
      ),
    ).toBeTruthy();
    // Nothing is sent before the confirmation.
    expect(server.calls.some((c) => c.method === "PUT")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Devret" }));
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Ayşe kişisini sahibi yap" })).toBeNull();
    });
    const put = server.calls.find((c) => c.method === "PUT");
    expect(put?.path).toBe("/items/t1/owner");
    expect(put?.body).toEqual({ user_id: "u2" });
    expect(put?.headers["Idempotency-Key"] ?? put?.headers["idempotency-key"]).toBeTruthy();
    // The old owner now sees themself as the assignee and can only leave.
    expect(await screen.findByRole("button", { name: "Ayrıl" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Üye ekle" })).toBeNull();
  });

  it("shows a member only how to leave", async () => {
    const asMember: ItemMembers = {
      members: [
        { user_id: "u2", display_name: "Ayşe", roles: ["owner"], via_goal: false },
        { user_id: "u1", display_name: "Ali", roles: ["watcher"], via_goal: false },
      ],
      pending: [],
      can_manage: false,
      synced_with: [],
    };
    const server = backend("u2", asMember);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    expect(await screen.findByText("Ali (sen)")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Üye ekle" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Ayşe kişisini çıkar" })).toBeNull();
    // N5: only the owner hands an item over.
    expect(screen.queryByRole("button", { name: /sahibi yap$/ })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Ayrıl" }));
    await waitFor(() => {
      expect(
        server.calls.some((c) => c.method === "DELETE" && c.path === "/items/t1/members/u1"),
      ).toBe(true);
    });
  });

  it("names who is on it through a goal and offers no way to remove them (D9)", async () => {
    const throughGoal: ItemMembers = {
      members: [
        { user_id: "u1", display_name: "Ali", roles: ["owner"], via_goal: false },
        { user_id: "u2", display_name: "Ayşe", roles: ["watcher"], via_goal: true },
      ],
      pending: [],
      can_manage: true,
      synced_with: [],
    };
    const server = backend("u1", throughGoal);
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    expect(await screen.findByText("İzleyici · hedef yoluyla")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Ayşe kişisini çıkar" })).toBeNull();
  });

  it("refuses nothing it cannot show: a failed list hides the section", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/t1": () => json(200, task("u1")),
      "GET /access/items/t1/explanation": () => apiError(404, "not_found"),
      "GET /items/t1/tags": () => json(200, []),
      "GET /items/t1/links": () => json(200, []),
      "GET /items/t1/members": () => apiError(500, "internal"),
    });
    await renderApp(server.api, "/?detail=item%3At1&panel=people", {
      tokenStore: memoryTokenStore("t"),
    });
    expect(await screen.findByRole("header", { name: "Ortak liste" })).toBeTruthy();
    expect(screen.queryByText("Üyeler")).toBeNull();
  });
});
