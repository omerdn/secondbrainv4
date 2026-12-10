import type { NotebookSummary, Tag, Team, TeamDetail, TeamMatrix } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import { i18n } from "@/lib/i18n";
import { inTeam, teamField, toggledPerson, widens } from "@/lib/teams";

import {
  apiError,
  type Call,
  fakeServer,
  json,
  memoryTokenStore,
  resetCredentials,
  user,
} from "./support/api";
import { renderApp, toSummary } from "./support/router";

const at = "2026-11-28T09:00:00Z";

const team = (role: Team["role"], over: Partial<Team> = {}): Team => ({
  id: "t1",
  name: "Ekip",
  color: "#16a34a",
  logo_url: null,
  created_at: at,
  role,
  ...over,
});

const detail = (role: Team["role"]): TeamDetail => ({
  team: team(role),
  members: [
    { user_id: "u1", display_name: "Ali", role, active: true },
    { user_id: "u2", display_name: "Ayşe", role: "member", active: true },
    { user_id: "u3", display_name: "Mehmet", role: "manager", active: true },
    { user_id: "u4", display_name: "Deniz", role: "member", active: false },
  ],
});

const matrix: TeamMatrix = {
  roles: [
    { role: "admin", item: ["view", "edit", "share", "link", "manage", "delete"], team: [] },
    { role: "manager", item: ["view", "edit", "share", "link", "manage"], team: ["assign"] },
    { role: "member", item: ["view", "edit"], team: ["create_items"] },
    { role: "guest", item: ["view"], team: [] },
  ],
};

const teamTag: Tag = {
  id: "tag1",
  team_id: "t1",
  name: "Sprint",
  color: null,
  created_at: at,
  updated_at: at,
};

const notebook: NotebookSummary = {
  item: {
    id: "n1",
    kind: "notebook",
    title: "Toplantılar",
    description: null,
    owner: { type: "team", team_id: "t1" },
    team_visibility: "assignees",
    created_by: "u1",
    created_at: at,
    updated_at: at,
    last_touched_at: at,
    archived_at: null,
    deleted_at: null,
  },
  is_default: false,
  shared: false,
};

const writes = (calls: Call[]) =>
  calls.filter((call) => call.method !== "GET").map((call) => `${call.method} ${call.path}`);

function server(role: Team["role"], extra: Record<string, (call: Call) => Response> = {}) {
  return fakeServer({
    "GET /me": () => json(200, user),
    "GET /teams": () => json(200, [team(role)]),
    "GET /team-invitations": () => json(200, []),
    "GET /teams/t1": () => json(200, detail(role)),
    "GET /teams/t1/matrix": () => json(200, matrix),
    "GET /tags": () => json(200, [teamTag]),
    "GET /notebooks": () => json(200, [notebook]),
    ...extra,
  });
}

const open = (s: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(s.api, url, { tokenStore: memoryTokenStore("t") });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("teams list (TK1, TK2, TK7)", () => {
  it("lists the teams; settings only for admins and managers", async () => {
    await open(server("member"), "/teams");
    expect(await screen.findByText("# Ekip")).toBeTruthy();
    expect(screen.getByText("Üye")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Ekip ayarları" })).toBeNull();
    expect(screen.getByRole("button", { name: "Ekip takımından ayrıl" })).toBeTruthy();
  });

  it("joins a team from an invitation", async () => {
    const s = server("admin", {
      "GET /team-invitations": () =>
        json(200, [
          { team_id: "t2", team_name: "Ofis", role: "member", invited_by: "u9", invited_at: at },
        ]),
      "POST /teams/t2/join": () => json(200, team("member", { id: "t2", name: "Ofis" })),
    });
    await open(s, "/teams");
    expect(await screen.findByText("Ofis takımına Üye olarak davet edildin.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Katıl" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["POST /teams/t2/join"]);
    });
  });

  it("asks before leaving and explains the last admin", async () => {
    const s = server("admin", {
      "POST /teams/t1/leave": () => apiError(422, "validation_failed"),
    });
    await open(s, "/teams");
    await fireEvent.press(await screen.findByRole("button", { name: "Ekip takımından ayrıl" }));
    expect(writes(s.calls)).toEqual([]);
    await fireEvent.press(screen.getByRole("button", { name: "Evet, ayrıl" }));
    expect(
      await screen.findByText("Takımın son admini ayrılamaz ya da rolünü bırakamaz."),
    ).toBeTruthy();
    expect(writes(s.calls)).toEqual(["POST /teams/t1/leave"]);
  });

  it("creates a team with a color", async () => {
    const s = server("admin", {
      "POST /teams": (call) => json(201, team("admin", call.body as Partial<Team>)),
    });
    await open(s, "/teams");
    await screen.findByText("# Ekip");
    const create = () => screen.getAllByRole("button", { name: "Takım oluştur" });
    await fireEvent.changeText(screen.getByLabelText("Takım adı"), " Ofis ");
    await fireEvent.press(screen.getByRole("button", { name: "#0ea5e9" }));
    await fireEvent.press(create()[0]!);
    await waitFor(() => {
      expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
        name: "Ofis",
        color: "#0ea5e9",
      });
    });
  });
});

describe("team settings (TK5)", () => {
  it("is not shown to members", async () => {
    await open(server("member"), "/teams/t1");
    expect(
      await screen.findByText("Takım ayarlarını yalnız takımın admin ve yöneticileri görür."),
    ).toBeTruthy();
    expect(screen.queryByText("Üyeler")).toBeNull();
  });

  it("is not shown outside the team", async () => {
    await open(server("admin", { "GET /teams/t1": () => apiError(404, "not_found") }), "/teams/t1");
    expect(
      await screen.findByText("Takım ayarlarını yalnız takımın admin ve yöneticileri görür."),
    ).toBeTruthy();
  });

  it("lets an admin change roles, remove members and invite by username", async () => {
    const s = server("admin", {
      "PUT /teams/t1/members/u2/role": () => new Response(null, { status: 204 }),
      "DELETE /teams/t1/members/u3": () => new Response(null, { status: 204 }),
      "POST /teams/t1/invitations/by-username": () => new Response(null, { status: 204 }),
    });
    await open(s, "/teams/t1");
    expect(await screen.findByText("Üyeler")).toBeTruthy();
    expect(screen.getByText("Davet bekliyor")).toBeTruthy();
    // Ayşe's row: the role chips follow her name.
    const managerChips = screen.getAllByRole("button", { name: "Yönetici" });
    await fireEvent.press(managerChips[1]!);
    await fireEvent.press(
      screen.getByRole("button", { name: "Mehmet adlı kişiyi takımdan çıkar" }),
    );
    await fireEvent.changeText(screen.getByLabelText("Davet edilecek kullanıcı adı"), " can ");
    await fireEvent.press(screen.getByRole("button", { name: "Davet et" }));
    expect(
      await screen.findByText("Bu kullanıcı adının bir hesabı varsa davet gönderildi."),
    ).toBeTruthy();
    expect(writes(s.calls)).toEqual([
      "PUT /teams/t1/members/u2/role",
      "DELETE /teams/t1/members/u3",
      "POST /teams/t1/invitations/by-username",
    ]);
    const invite = s.calls.find((call) => call.path.endsWith("by-username"));
    expect(invite?.body).toEqual({ username: "can", role: "member" });
    expect((s.calls.find((call) => call.method === "PUT") as Call).body).toEqual({
      role: "manager",
    });
  });

  it("says when the username is malformed or one's own", async () => {
    const s = server("admin", {
      "POST /teams/t1/invitations/by-username": () => apiError(422, "validation_failed"),
    });
    await open(s, "/teams/t1");
    await fireEvent.changeText(
      await screen.findByLabelText("Davet edilecek kullanıcı adı"),
      "can@example.com",
    );
    await fireEvent.press(screen.getByRole("button", { name: "Davet et" }));
    expect(
      await screen.findByText("Geçerli bir kullanıcı adı yaz; kendini davet edemezsin."),
    ).toBeTruthy();
    expect(screen.queryByText("Bu kullanıcı adının bir hesabı varsa davet gönderildi.")).toBeNull();
  });

  it("lets a manager remove members but not managers, nor change roles", async () => {
    await open(server("manager"), "/teams/t1");
    expect(await screen.findByText("Üyeler")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Ayşe adlı kişiyi takımdan çıkar" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Mehmet adlı kişiyi takımdan çıkar" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Misafir" })).toBeTruthy(); // invite role only
    expect(await screen.findByText("Yetkileri yalnız adminler değiştirir.")).toBeTruthy();
  });

  it("edits the permission matrix (TK3)", async () => {
    const s = server("admin", {
      "PUT /teams/t1/matrix": (call) => json(200, call.body),
    });
    await open(s, "/teams/t1");
    expect(await screen.findByText("Yetkiler")).toBeTruthy();
    // "Bağlama" (link) chips in role order: manager, member, guest.
    const link = await screen.findAllByRole("button", { name: "Bağlama" });
    await fireEvent.press(link[1]!);
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PUT /teams/t1/matrix"]);
    });
    const saved = s.calls.find((call) => call.method === "PUT")?.body as TeamMatrix;
    expect(saved.roles.find((row) => row.role === "member")?.item).toEqual([
      "view",
      "edit",
      "link",
    ]);
  });

  it("manages team tags and notebooks (E3, Y2)", async () => {
    const s = server("admin", {
      "POST /teams/t1/tags": (call) =>
        json(201, { ...teamTag, id: "tag2", ...(call.body as object) }),
      "DELETE /tags/tag1": () => new Response(null, { status: 204 }),
      "POST /teams/t1/notebooks": (call) =>
        json(201, {
          item: { ...notebook.item, ...(call.body as object) },
          is_default: false,
          pages: [],
        }),
    });
    await open(s, "/teams/t1");
    // In the top strip (E5) and in the team's tag list.
    expect(await screen.findAllByText("# Sprint")).toHaveLength(2);
    expect(await screen.findByText("Toplantılar")).toBeTruthy();
    expect(screen.getAllByText("Seçili kişiler").length).toBeGreaterThan(0);
    await fireEvent.press(screen.getByRole("button", { name: "Sprint etiketini sil" }));
    await fireEvent.changeText(screen.getByLabelText("Yeni takım etiketi"), "Acil");
    await fireEvent.press(screen.getByRole("button", { name: "Etiket ekle" }));
    await fireEvent.changeText(screen.getByLabelText("Yeni takım defteri"), "Planlar");
    const chosen = screen.getAllByRole("button", { name: "Seçili kişiler" });
    await fireEvent.press(chosen[chosen.length - 1]!);
    await fireEvent.press(screen.getByRole("button", { name: "Defter oluştur" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual([
        "DELETE /tags/tag1",
        "POST /teams/t1/tags",
        "POST /teams/t1/notebooks",
      ]);
    });
    const created = s.calls.find((call) => call.path === "/teams/t1/notebooks");
    expect(created?.body).toEqual({ title: "Planlar", visibility: "assignees" });
  });
});

describe("team dashboard (TK6)", () => {
  const task = (id: string, title: string) => ({ ...notebook.item, id, kind: "task", title });
  const board = {
    today: "2026-11-28",
    goals: [
      {
        item: { ...task("g1", "Çeyrek"), kind: "goal" },
        start_date: "2026-11-01",
        end_date: "2026-12-31",
        actual: 0.4,
        expected: 0.5,
        pace: 0.8,
      },
    ],
    routines: [{ item: { ...task("r1", "Stand-up"), kind: "routine" }, scheduled: 7, complete: 5 }],
    adherence_days: 7,
    overdue: [{ item: task("k1", "Rapor"), due_date: "2026-11-24", done: 1, total: 3 }],
  };
  const event = {
    id: "e1",
    actor_id: "u2",
    item_id: "k1",
    item_kind: "task",
    item_title: "Rapor",
    kind: "completed",
    related_item_id: null,
    member_user_id: null,
    member_role: null,
    created_at: at,
    reactions: [],
  };

  it("opens from the list for every member", async () => {
    const s = server("member", {
      "GET /teams/t1/dashboard": () => json(200, board),
      "GET /activity": () => json(200, { items: [], next_cursor: null }),
    });
    await open(s, "/teams");
    await fireEvent.press(await screen.findByRole("button", { name: "Ekip panosu" }));
    expect(await screen.findByText("Aktif hedefler")).toBeTruthy();
  });

  it("shows goals, routine adherence, overdue tasks and the team's activity", async () => {
    const s = server("member", {
      "GET /teams/t1/dashboard": () => json(200, board),
      "GET /activity": () => json(200, { items: [event], next_cursor: null }),
    });
    await open(s, "/teams/t1/dashboard");
    expect(await screen.findByText("Gerçekleşen %40 · tempo %80")).toBeTruthy();
    expect(screen.getByText("Rutin uyumu (son 7 gün)")).toBeTruthy();
    expect(screen.getByText("5/7 gün tamamlandı")).toBeTruthy();
    expect(screen.getByText("Son tarih 24.11.2026 · 1/3 alt görev")).toBeTruthy();
    expect(await screen.findByText("Ayşe, Rapor nesnesini tamamladı")).toBeTruthy();
    const feed = s.calls.find((call) => call.path.startsWith("/activity"));
    const filter = new URL(`http://x${feed?.path ?? ""}`).searchParams.get("filter");
    expect(JSON.parse(filter ?? "null")).toEqual({ team_ids: ["t1"] });
    await fireEvent.press(screen.getByRole("link", { name: "Rapor" }));
    await waitFor(() => {
      expect(s.calls.some((call) => call.path === "/tasks/k1")).toBe(true);
    });
  });

  it("says when there is nothing, and shows nothing outside the team", async () => {
    const empty = { ...board, goals: [], routines: [], overdue: [] };
    await open(
      server("member", {
        "GET /teams/t1/dashboard": () => json(200, empty),
        "GET /activity": () => json(200, { items: [], next_cursor: null }),
      }),
      "/teams/t1/dashboard",
    );
    expect(await screen.findByText("Takımın aktif hedefi yok.")).toBeTruthy();
    expect(screen.getByText("Geciken görev yok.")).toBeTruthy();
  });

  it("is not shown to someone outside the team", async () => {
    await open(
      server("member", {
        "GET /teams/t1": () => apiError(404, "not_found"),
        "GET /teams/t1/dashboard": () => json(200, board),
        "GET /activity": () => json(200, { items: [event], next_cursor: null }),
      }),
      "/teams/t1/dashboard",
    );
    expect(await screen.findByText("Bu panoyu yalnız takımın üyeleri görür.")).toBeTruthy();
    expect(screen.queryByText("Rapor")).toBeNull();
  });
});

describe("team activity log (A1, A2, T5.2.3)", () => {
  const event = (id: string, actor: string, kind: string, title: string) => ({
    id,
    actor_id: actor,
    item_id: `i-${id}`,
    item_kind: "task",
    item_title: title,
    kind,
    related_item_id: null,
    member_user_id: null,
    member_role: null,
    created_at: at,
    reactions: [],
  });
  const filterOf = (call: Call | undefined) =>
    JSON.parse(new URL(`http://x${call?.path ?? ""}`).searchParams.get("filter") ?? "null") as {
      team_ids?: string[];
      people?: string[];
      kinds?: string[];
      since?: string;
    };
  const feeds = (calls: Call[]) => calls.filter((call) => call.path.startsWith("/activity"));

  it("opens from the dashboard and lists what the server returns", async () => {
    const s = server("member", {
      "GET /teams/t1/dashboard": () =>
        json(200, { today: "2026-11-28", goals: [], routines: [], adherence_days: 7, overdue: [] }),
      "GET /activity": () =>
        json(200, { items: [event("e1", "u2", "completed", "Rapor")], next_cursor: null }),
    });
    await open(s, "/teams/t1/dashboard");
    await fireEvent.press(await screen.findByRole("button", { name: "Tüm aktivite log'u" }));
    expect(await screen.findByText("Ekip aktiviteleri")).toBeTruthy();
    expect(await screen.findAllByText("Ayşe, Rapor nesnesini tamamladı")).toBeTruthy();
  });

  it("narrows by person, kind and date, always within the team", async () => {
    const s = server("member", {
      "GET /activity": () => json(200, { items: [], next_cursor: null }),
    });
    await open(s, "/teams/t1/activity");
    expect(await screen.findByText("Eşleşen aktivite yok.")).toBeTruthy();
    expect(filterOf(feeds(s.calls).at(-1))).toEqual({ team_ids: ["t1"] });

    await fireEvent.press(screen.getByRole("button", { name: "Mehmet" }));
    await fireEvent.press(screen.getByRole("button", { name: "Ayşe" }));
    await fireEvent.press(screen.getByRole("button", { name: "Tamamlama" }));
    const before = Date.now();
    await fireEvent.press(screen.getByRole("button", { name: "Son 7 gün" }));
    await waitFor(() => {
      expect(filterOf(feeds(s.calls).at(-1)).since).toBeDefined();
    });
    const last = filterOf(feeds(s.calls).at(-1));
    // People keep the members' order; the date range starts 7 days back from now.
    expect(last).toMatchObject({ team_ids: ["t1"], people: ["u2", "u3"], kinds: ["completed"] });
    const since = Date.parse(last.since ?? "");
    expect(before - since).toBeGreaterThanOrEqual(7 * 86_400_000 - 1000);
    expect(before - since).toBeLessThan(7 * 86_400_000 + 60_000);

    // Choosing a value again clears it.
    await fireEvent.press(screen.getByRole("button", { name: "Son 7 gün" }));
    await fireEvent.press(screen.getByRole("button", { name: "Tamamlama" }));
    await waitFor(() => {
      expect(filterOf(feeds(s.calls).at(-1))).toEqual({ team_ids: ["t1"], people: ["u2", "u3"] });
    });
  });

  it("loads more pages with the cursor", async () => {
    const s = server("member", {
      "GET /activity": (call) =>
        call.path.includes("cursor=c2")
          ? json(200, { items: [event("e2", "u3", "created", "Plan")], next_cursor: null })
          : json(200, { items: [event("e1", "u2", "completed", "Rapor")], next_cursor: "c2" }),
    });
    await open(s, "/teams/t1/activity");
    expect(await screen.findByText("Ayşe, Rapor nesnesini tamamladı")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Daha fazla göster" }));
    expect(await screen.findByText("Mehmet, Plan nesnesini oluşturdu")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Daha fazla göster" })).toBeNull();
  });

  it("shows nothing to someone outside the team (V9)", async () => {
    const s = server("member", {
      "GET /teams/t1": () => apiError(404, "not_found"),
      "GET /activity": () =>
        json(200, { items: [event("e1", "u2", "completed", "Rapor")], next_cursor: null }),
    });
    await open(s, "/teams/t1/activity");
    expect(await screen.findByText("Bu log'u yalnız takımın üyeleri görür.")).toBeTruthy();
    expect(screen.queryByText(/Rapor/)).toBeNull();
    expect(feeds(s.calls)).toHaveLength(0);
  });
});

describe("team items (V7, V12, TK4, T5.2.5)", () => {
  const teamTask = (visibility: "all" | "assignees") => ({
    ...notebook.item,
    id: "k1",
    kind: "task",
    title: "Rapor",
    team_visibility: visibility,
  });
  const itemRoutes = (visibility: "all" | "assignees", permissions: string[]) => ({
    "GET /items/k1": () => json(200, teamTask(visibility)),
    "GET /access/items/k1/explanation": () =>
      json(200, { permissions, reasons: [{ kind: "team_role", role: "admin" }] }),
    "GET /items/k1/tags": () => json(200, []),
    "GET /items/k1/links": () => json(200, []),
    "GET /items/k1/members": () =>
      json(200, { members: [], pending: [], can_manage: false, synced_with: [] }),
  });

  it("creates a task in a team with its mode, assignees and watchers", async () => {
    const created = {
      item: teamTask("assignees"),
      start_date: null,
      due_date: null,
      subtasks: [],
      tags: [],
      pages: [],
      member_ids: [],
    };
    const s = server("member", {
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "POST /tasks": () => json(201, created),
      "GET /tasks/k1": () => json(200, created),
    });
    await open(s, "/tasks");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni görev" }));
    await fireEvent.changeText(screen.getByLabelText("Başlık"), "Rapor");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Alt kırılım 1"), "Taslak");
    await toSummary();
    // Personal by default; the team brings its mode and people.
    expect(await screen.findByRole("button", { name: "Ben" })).toBeTruthy();
    // The list's filter bar has a team chip too; the form's comes last.
    const teamChips = screen.getAllByRole("button", { name: "Ekip" });
    await fireEvent.press(teamChips[teamChips.length - 1]!);
    await fireEvent.press(await screen.findByRole("button", { name: "Seçili kişiler" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Sorumlu: Ayşe" }));
    await fireEvent.press(screen.getByRole("button", { name: "İzleyici: Mehmet" }));
    // Someone is an assignee or a watcher, not both; the creator and former members are not
    // offered (N3).
    await fireEvent.press(screen.getByRole("button", { name: "İzleyici: Ayşe" }));
    expect(screen.queryByRole("button", { name: "Sorumlu: Ali" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Sorumlu: Deniz" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    await waitFor(() => {
      expect(s.calls.find((call) => call.method === "POST")?.body).toEqual({
        title: "Rapor",
        subtasks: [{ title: "Taslak" }],
        team: { team_id: "t1", visibility: "assignees", watchers: ["u3", "u2"] },
      });
    });
  });

  it("asks before showing an item to the whole team, and lists who would see it", async () => {
    const s = server("admin", {
      ...itemRoutes("assignees", ["view", "edit", "manage"]),
      "POST /access/preview": () =>
        json(200, {
          items: [{ item_id: "k1", kind: "task", title: "Rapor", new_viewers: ["u3"] }],
          people: [{ id: "u3", display_name: "Mehmet" }],
        }),
      "PUT /items/k1/visibility": () => json(200, teamTask("all")),
    });
    await open(s, "/?detail=item%3Ak1&panel=people");
    // The team badge.
    expect(await screen.findByText("# Ekip")).toBeTruthy();
    await fireEvent.press(await screen.findByRole("button", { name: "Tüm takım" }));
    expect(await screen.findByText("Mehmet")).toBeTruthy();
    const preview = s.calls.find((call) => call.path === "/access/preview");
    expect(preview?.body).toEqual({ action: "set_visibility", item_id: "k1", visibility: "all" });
    expect(writes(s.calls)).toEqual(["POST /access/preview"]);
    await fireEvent.press(screen.getByRole("button", { name: "Takıma göster" }));
    await waitFor(() => {
      expect(writes(s.calls)).toContain("PUT /items/k1/visibility");
    });
    const put = s.calls.find((call) => call.method === "PUT");
    expect(put?.body).toEqual({ visibility: "all" });
  });

  it("narrows at once, without asking", async () => {
    const s = server("admin", {
      ...itemRoutes("all", ["view", "edit", "manage"]),
      "PUT /items/k1/visibility": () => json(200, teamTask("assignees")),
    });
    await open(s, "/?detail=item%3Ak1&panel=people");
    await fireEvent.press(await screen.findByRole("button", { name: "Seçili kişiler" }));
    await waitFor(() => {
      expect(writes(s.calls)).toEqual(["PUT /items/k1/visibility"]);
    });
  });

  it("does not let someone change the mode without the manage right", async () => {
    const viewer = server("member", itemRoutes("all", ["view", "edit"]));
    await open(viewer, "/?detail=item%3Ak1&panel=people");
    expect(await screen.findByText("Takımda kim görür")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Seçili kişiler" })).toBeNull();
  });
});

describe("team placement model (T5.2.5)", () => {
  it("leaves a personal item without a team and drops empty lists", () => {
    expect(teamField(null)).toEqual({});
    expect(teamField(inTeam("t1", null))).toEqual({ team: { team_id: "t1", visibility: "all" } });
  });

  it("keeps the mode but not the people when the team changes", () => {
    const placed = { team_id: "t1", visibility: "assignees" as const, assignees: ["u2"] };
    expect(inTeam("t2", placed)).toEqual({
      team_id: "t2",
      visibility: "assignees",
      assignees: [],
      watchers: [],
    });
    expect(inTeam(null, placed)).toBeNull();
  });

  it("makes someone an assignee or a watcher, never both", () => {
    const placed = { team_id: "t1", assignees: ["u2"], watchers: [] };
    const watcher = toggledPerson(placed, "watchers", "u2");
    expect(watcher).toMatchObject({ assignees: [], watchers: ["u2"] });
    expect(toggledPerson(watcher, "watchers", "u2")).toMatchObject({ assignees: [], watchers: [] });
  });

  it("warns only when a mode lets more people in (V7)", () => {
    expect(widens("assignees", "all")).toBe(true);
    expect(widens("all", "assignees")).toBe(false);
    expect(widens(null, "all")).toBe(false);
    expect(widens("assignees", "assignees")).toBe(false);
  });
});
