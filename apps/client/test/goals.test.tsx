import type { Goal, GoalProgress, Item } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import {
  daysLeft,
  dateErrors,
  datesRequest,
  emptyGoalForm,
  equalShares,
  goalErrors,
  goalPhase,
  goalRequest,
  emptyPicks,
  linkCounts,
  linkCandidates,
  paceTone,
  percent,
  pickedIds,
  pickFilter,
  togglePick,
} from "@/features/goals/model";
import { i18n } from "@/lib/i18n";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-11-26T12:00:00Z";

const item = (id: string, kind: string, title: string): Item => ({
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
});

const goalItem = item("g1", "goal", "Kitap yılı");
const task = item("t1", "task", "Rapor yaz");
const routine = item("r1", "routine", "Her gün oku");
const page = item("p1", "page", "Notlar");

const goal = (links: Goal["links"] = [], pending_access: Goal["pending_access"] = []): Goal => ({
  item: goalItem,
  start_date: "2026-12-01",
  end_date: "2026-12-31",
  completed_at: null,
  links,
  pending_access,
});

const link = (target: Item) => ({
  item: target,
  contributes: target.kind !== "page",
});

const noProgress: GoalProgress = {
  today: "2026-11-26",
  actual: 0,
  expected: 0,
  pace: 1,
  items: [],
};

const open = (server: ReturnType<typeof fakeServer>, url: string) =>
  renderApp(server.api, url, { tokenStore: memoryTokenStore("t") });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("goal model (D1-D3)", () => {
  it("requires both dates in order (D1)", () => {
    expect(goalErrors(emptyGoalForm)).toEqual({
      title: "required",
      startDate: "required",
      endDate: "required",
    });
    const filled = { ...emptyGoalForm, title: "Kitap" };
    expect(goalErrors({ ...filled, startDate: "2026-12-01", endDate: "2026-13-01" })).toEqual({
      endDate: "invalidDay",
    });
    expect(goalErrors({ ...filled, startDate: "2026-12-02", endDate: "2026-12-01" })).toEqual({
      endDate: "endBeforeStart",
    });
    expect(goalRequest({ ...filled, startDate: "2026-12-01" })).toBeNull();
    expect(
      goalRequest({ ...filled, startDate: " 2026-12-01", endDate: "2026-12-01", description: " " }),
    ).toEqual({ title: "Kitap", start_date: "2026-12-01", end_date: "2026-12-01" });
  });

  it("offers only items that can still be linked (D2)", () => {
    const goalLike = item("g2", "goal", "Başka hedef");
    const trashed = { ...item("t2", "task", "Silinen"), deleted_at: at };
    const all = [task, routine, page, goalLike, trashed];
    expect(linkCandidates(all, [link(task)], "").map((i) => i.id)).toEqual(["r1", "p1"]);
    expect(linkCandidates(all, [], "OKU").map((i) => i.id)).toEqual(["r1"]);
  });

  it("asks for what a new goal may take and keeps each pick once (D8)", () => {
    expect(pickFilter("task", null)).toEqual({ kinds: ["task"], unshared: true });
    expect(pickFilter("tracker", "team1")).toEqual({ kinds: ["tracker"], team_ids: ["team1"] });
    const picked = togglePick(emptyPicks, "task", { id: "t1", title: "Rapor yaz" });
    const both = togglePick(picked, "routine", { id: "r1", title: "Her gün oku" });
    expect(pickedIds(both)).toEqual(["t1", "r1"]);
    expect(togglePick(both, "task", { id: "t1", title: "Rapor yaz" }).task).toEqual([]);
    expect(emptyPicks.task).toEqual([]);
  });

  it("gives every item that counts the same share (D3)", () => {
    const shares = equalShares([link(task), link(routine), link(page)]);
    expect(shares.get("t1")).toBe(0.5);
    expect(shares.get("r1")).toBe(0.5);
    expect(shares.has("p1")).toBe(false);
    expect(equalShares([link(page)]).size).toBe(0);
  });
});

describe("moving a goal's dates (D1, D7)", () => {
  const current = { start_date: "2026-12-01", end_date: "2026-12-31" };

  it("checks both dates as at creation", () => {
    expect(dateErrors("", "2026-12-31")).toEqual({ startDate: "required" });
    expect(dateErrors("2026-12-01", "")).toEqual({ endDate: "required" });
    expect(dateErrors("2026-12-10", "2026-12-01")).toEqual({ endDate: "endBeforeStart" });
    expect(dateErrors("2026-13-01", "2026-12-01")).toEqual({ startDate: "invalidDay" });
    expect(dateErrors("2026-12-01", "2026-12-01")).toEqual({});
  });

  it("sends only the dates that changed", () => {
    expect(datesRequest(current, "2026-12-01", "2027-01-15")).toEqual({ end_date: "2027-01-15" });
    expect(datesRequest(current, " 2026-11-20 ", "2026-12-31")).toEqual({
      start_date: "2026-11-20",
    });
    expect(datesRequest(current, "2026-12-01", "2026-12-31")).toBeNull();
    expect(datesRequest(current, "2026-12-31", "2026-12-01")).toBeNull();
  });
});

describe("goal progress display (D4, D6)", () => {
  it("rounds shares to percentages and reads the pace", () => {
    expect(percent(0.426)).toBe(43);
    expect(percent(-1)).toBe(0);
    expect(percent(1.5)).toBe(150);
    expect(paceTone(1)).toBe("ahead");
    expect(paceTone(1.4)).toBe("ahead");
    expect(paceTone(0.85)).toBe("onTrack");
    expect(paceTone(0.5)).toBe("behind");
  });

  it("shows both indicators together and each item's contribution", async () => {
    const progress: GoalProgress = {
      today: "2026-11-26",
      actual: 0.3,
      expected: 0.4,
      pace: 0.75,
      items: [
        {
          item: routine,
          done: 6,
          total: 15,
          expected_to_date: 8,
          actual: 0.4,
          expected: 8 / 15,
          share: 0.75,
          contribution: 0.3,
          not_started: false,
        },
        {
          item: task,
          done: 0,
          total: 0,
          expected_to_date: 0,
          actual: 0,
          expected: 0,
          share: 0,
          contribution: 0,
          not_started: true,
        },
      ],
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /goals/g1": () => json(200, goal([link(routine), link(task)])),
      "GET /goals/g1/progress": () => json(200, progress),
    });
    await open(server, "/goals/g1");
    expect(await screen.findByText("Gerçekleşen: %30")).toBeTruthy();
    expect(screen.getByText("Tempo: plana göre %75")).toBeTruthy();
    expect(screen.getByText("Plandan geridesin · Bugüne kadar beklenen: %40")).toBeTruthy();
    expect(screen.getByText("Gerçekleşen %40 · beklenen %53")).toBeTruthy();
    expect(screen.getByText("6 / 15 · beklenen 8")).toBeTruthy();
    expect(screen.getByText("Hedefe katkısı: %30 (payı %75)")).toBeTruthy();
    expect(screen.getByText("Henüz başlamadı; hesaba katılmıyor.")).toBeTruthy();
    // The caller's own day goes with the request.
    const call = server.calls.find((c) => c.path.startsWith("/goals/g1/progress"));
    expect(call?.path).toMatch(/today=\d{4}-\d{2}-\d{2}/);
  });

  it("offers a retry when progress cannot load", async () => {
    await open(
      fakeServer({
        "GET /me": () => json(200, user),
        "GET /goals/g1": () => json(200, goal()),
        "GET /goals/g1/progress": () => json(500, { error: { code: "internal", message: "x" } }),
      }),
      "/goals/g1",
    );
    expect(await screen.findByText("İlerleme yüklenemedi")).toBeTruthy();
  });
});

describe("goals page (design: Hedefler, D4, T7.8.10)", () => {
  it("sorts goals by their end day and counts what is linked", () => {
    const phase = (end_date: string, completed_at: string | null = null) =>
      goalPhase({ end_date, completed_at }, "2026-12-12");
    expect(phase("2026-12-31")).toBe("running");
    expect(phase("2026-12-12")).toBe("running");
    expect(phase("2026-12-11")).toBe("ended");
    // D11: marked done, whatever the dates say.
    expect(phase("2026-12-31", at)).toBe("completed");
    expect(phase("2026-12-11", at)).toBe("completed");
    expect(daysLeft("2026-12-31", "2026-12-12")).toBe(19);
    expect(daysLeft("2026-12-12", "2026-12-12")).toBe(0);
    expect(daysLeft("2026-12-10", "2026-12-12")).toBe(-2);
    expect(linkCounts([link(task), link(routine), link(page)])).toEqual({
      tasks: 1,
      routines: 1,
      other: 1,
    });
  });

  it("shows each goal with both indicators and its links, on its tab", async () => {
    const running = item("g1", "goal", "Kitap yılı");
    const ended = item("g2", "goal", "Kasım koşusu");
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": () => json(200, { items: [running, ended], next_cursor: null }),
      "GET /goals/g1": () =>
        json(200, { ...goal([link(task), link(routine)]), end_date: "2099-12-31" }),
      "GET /goals/g2": () =>
        json(200, {
          ...goal(),
          item: ended,
          start_date: "2020-11-01",
          end_date: "2020-11-30",
        }),
      "GET /goals/g1/progress": () =>
        json(200, { ...noProgress, actual: 0.3, expected: 0.4, pace: 0.75 }),
      "GET /goals/g2/progress": () => json(200, noProgress),
    });
    await open(server, "/goals");
    expect(await screen.findByText("Gerçekleşen: %30")).toBeTruthy();
    expect(screen.getByText("Tempo: plana göre %75")).toBeTruthy();
    expect(screen.getByText("Bağlı görevler")).toBeTruthy();
    expect(screen.getByText("Hedefler nasıl işler?")).toBeTruthy();
    expect(screen.queryByRole("link", { name: "Kasım koşusu" })).toBeNull();
    expect(await screen.findByRole("tab", { name: "Süresi dolan, 1" })).toBeTruthy();

    await fireEvent.press(screen.getByRole("tab", { name: "Süresi dolan, 1" }));
    expect(await screen.findByRole("link", { name: "Kasım koşusu" })).toBeTruthy();
    expect(screen.queryByRole("link", { name: "Kitap yılı" })).toBeNull();
    expect(await screen.findByText("Süresi doldu")).toBeTruthy();
    expect(screen.getByText("Bu hedefe henüz bir şey bağlanmadı")).toBeTruthy();

    await fireEvent.press(screen.getByRole("link", { name: "Kasım koşusu" }));
    // The detail opens with each item's contribution (D6).
    expect(await screen.findByText("Katkılar")).toBeTruthy();
  });
});

describe("completing a goal by hand (D11)", () => {
  const completionServer = (permissions: string[]) => {
    let completed_at: string | null = null;
    const current = () => ({ ...goal(), end_date: "2099-12-31", completed_at });
    return fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": () => json(200, { items: [goalItem], next_cursor: null }),
      "GET /access/items/g1/explanation": () =>
        json(200, { permissions, reasons: [{ kind: "owner" }] }),
      "GET /goals/g1": () => json(200, current()),
      "GET /goals/g1/progress": () => json(200, noProgress),
      "PUT /goals/g1/completion": () => {
        completed_at = at;
        return json(200, current());
      },
      "DELETE /goals/g1/completion": () => {
        completed_at = null;
        return json(200, current());
      },
    });
  };

  it("completes, moves to its tab and can be taken back", async () => {
    const server = completionServer(["view", "edit"]);
    await open(server, "/goals/g1");
    await fireEvent.press(await screen.findByRole("button", { name: "Hedefi tamamla" }));
    expect(await screen.findByText("26.11.2026 tarihinde tamamlandı")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Yeniden aç" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Geri al" }));
    expect(await screen.findByRole("button", { name: "Hedefi tamamla" })).toBeTruthy();
    const sent = server.calls.filter((call) => call.path.endsWith("/completion"));
    expect(sent.map((call) => call.method)).toEqual(["PUT", "DELETE"]);
  });

  it("lists a completed goal under its own tab", async () => {
    const server = completionServer(["view", "edit"]);
    await server.api.goals.complete("g1", { idempotencyKey: "k" });
    await open(server, "/goals");
    await fireEvent.press(await screen.findByRole("tab", { name: "Tamamlanan, 1" }));
    expect(await screen.findByRole("link", { name: "Kitap yılı" })).toBeTruthy();
    expect(screen.getByText("Tamamlandı")).toBeTruthy();
    expect(screen.getByRole("tab", { name: "Süren, 0" })).toBeTruthy();
  });

  it("offers nothing to someone who only watches", async () => {
    const server = completionServer(["view"]);
    await open(server, "/goals/g1");
    expect(await screen.findByText("Katkılar")).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.some((call) => call.path.startsWith("/access/items/g1"))).toBe(true);
    });
    expect(screen.queryByRole("button", { name: "Hedefi tamamla" })).toBeNull();
  });
});

describe("goals screens (D1-D3)", () => {
  it("validates each step before going on, then opens the goal", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "POST /goals": () => json(201, goal()),
      "GET /goals/g1": () => json(200, goal()),
    });
    await open(server, "/goals");
    expect(await screen.findByText("Henüz hedefin yok")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Yeni hedef" }));
    expect(screen.getByText("Adım 1 / 6")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getByText("Bu alan gerekli.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Kitap yılı");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(screen.getAllByText("Bu alan gerekli.")).toHaveLength(2);
    await fireEvent.changeText(screen.getByLabelText("Başlangıç"), "01.12.2026");
    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "31.12.2026");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    // The linking steps are optional and offer nothing here.
    expect(await screen.findByText("Bağlanabilecek görev yok.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Atla" }));
    await fireEvent.press(screen.getByRole("button", { name: "Atla" }));
    await fireEvent.press(screen.getByRole("button", { name: "Atla" }));
    expect(screen.getByText("Adım 6 / 6")).toBeTruthy();
    expect(server.calls.some((call) => call.method === "POST")).toBe(false);
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByRole("header", { name: "Kitap yılı" })).toBeTruthy();
    expect(server.calls.find((call) => call.method === "POST")?.body).toEqual({
      title: "Kitap yılı",
      start_date: "2026-12-01",
      end_date: "2026-12-31",
    });
    expect(server.calls.some((call) => call.method === "PUT")).toBe(false);
  });

  it("offers only items a new goal may take and links the chosen ones (D8, T7.7.25)", async () => {
    let current = goal();
    const filters: unknown[] = [];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /items/filter": (call) => {
        const filter = JSON.parse(
          new URLSearchParams(call.path.split("?")[1]).get("filter") ?? "{}",
        ) as { kinds?: string[] };
        filters.push(filter);
        const byKind: Record<string, Item[]> = { task: [task], routine: [routine] };
        return json(200, { items: byKind[filter.kinds?.[0] ?? ""] ?? [], next_cursor: null });
      },
      "POST /goals": () => json(201, current),
      "PUT /goals/g1/links/t1": () => {
        current = goal([link(task)]);
        return json(200, current);
      },
      "PUT /goals/g1/links/r1": () => {
        current = goal([link(task), link(routine)]);
        return json(200, current);
      },
      "GET /goals/g1": () => json(200, current),
      "GET /goals/g1/progress": () => json(200, noProgress),
    });
    await open(server, "/goals");
    await fireEvent.press(await screen.findByRole("button", { name: "Yeni hedef" }));
    await fireEvent.changeText(screen.getByLabelText("Ad"), "Kitap yılı");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    await fireEvent.changeText(screen.getByLabelText("Başlangıç"), "01.12.2026");
    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "31.12.2026");
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(
      await screen.findByText(
        "Yalnız senin görebildiğin nesneler listelenir; paylaşılanları hedefi oluşturduktan sonra bağlayabilirsin.",
      ),
    ).toBeTruthy();
    await fireEvent.press(await screen.findByRole("checkbox", { name: "Rapor yaz" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(await screen.findByRole("checkbox", { name: "Her gün oku" })).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Rutin ara"), "yok");
    expect(screen.queryByRole("checkbox", { name: "Her gün oku" })).toBeNull();
    await fireEvent.changeText(screen.getByLabelText("Rutin ara"), "oku");
    await fireEvent.press(screen.getByRole("checkbox", { name: "Her gün oku" }));
    await fireEvent.press(screen.getByRole("button", { name: "İleri" }));
    expect(await screen.findByText("Bağlanabilecek takip yok.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Atla" }));
    // The summary lists what was chosen; each kind opens its step again.
    expect(screen.getByText("Rapor yaz")).toBeTruthy();
    expect(screen.getByText("Her gün oku")).toBeTruthy();
    expect(screen.getByText("Seçilmedi")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Oluştur" }));
    expect(await screen.findByRole("header", { name: "Kitap yılı" })).toBeTruthy();
    // Other screens list items too; these are the wizard's.
    expect(filters.filter((filter) => Object.hasOwn(filter as object, "unshared"))).toEqual([
      { kinds: ["task"], unshared: true },
      { kinds: ["routine"], unshared: true },
      { kinds: ["tracker"], unshared: true },
    ]);
    const puts = server.calls.filter((call) => call.method === "PUT");
    expect(puts.map((call) => call.path)).toEqual(["/goals/g1/links/t1", "/goals/g1/links/r1"]);
    expect(puts.map((call) => call.headers["Idempotency-Key"])).toEqual([
      "key-link-t1",
      "key-link-r1",
    ]);
  });

  it("links an item with an equal share and removes it (D3)", async () => {
    let current = goal([link(page)]);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /goals/g1": () => json(200, current),
      "GET /goals/g1/progress": () => json(200, noProgress),
      // The goals list behind the detail modal asks for goals only; the picker asks for the rest.
      "GET /items/filter": (call) =>
        json(200, {
          items: call.path.includes("goal") ? [] : [task, routine, page],
          next_cursor: null,
        }),
      // Nobody new would see the task (K2): it links without a warning.
      "POST /access/preview": () => json(200, { items: [], people: [] }),
      "PUT /goals/g1/links/t1": () => {
        current = goal([link(page), link(routine), link(task)]);
        return json(200, current);
      },
      "DELETE /goals/g1/links/t1": () => {
        current = goal([link(page)]);
        return json(200, current);
      },
    });
    await open(server, "/goals/g1");
    expect(await screen.findByRole("header", { name: "Kitap yılı" })).toBeTruthy();
    expect(screen.getByText("Sayfalar ilerlemeye etki etmez.")).toBeTruthy();

    await fireEvent.press(screen.getByRole("button", { name: "Nesne bağla" }));
    // Already linked items are not offered again.
    expect(await screen.findByRole("button", { name: "Görev: Rapor yaz" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Sayfa: Notlar" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Görev: Rapor yaz" }));
    // Every item that counts has the same share; there is no weight to set.
    expect(await screen.findAllByText("Payı: %50")).toHaveLength(2);
    expect(screen.queryByLabelText(/ağırlığı$/)).toBeNull();
    const puts = server.calls.filter((call) => call.method === "PUT");
    expect(puts).toHaveLength(1);
    expect(puts[0]?.body).toBeUndefined();

    await fireEvent.press(screen.getByRole("button", { name: "Rapor yaz bağlantısını kaldır" }));
    await waitFor(() => {
      expect(screen.queryByText("Payı: %50")).toBeNull();
    });
    expect(server.calls.some((call) => call.method === "DELETE")).toBe(true);
  });

  it("marks who waits for an item's owner, and says so when pressed (D10)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /goals/g1": () => json(200, goal([link(task)], [{ user_id: "u3", item_id: "t1" }])),
      "GET /goals/g1/progress": () => json(200, noProgress),
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "GET /items/g1/members": () =>
        json(200, {
          members: [
            { user_id: "u1", display_name: "Ali", roles: ["owner"], via_goal: false },
            { user_id: "u3", display_name: "Cem", roles: ["watcher"], via_goal: false },
          ],
          pending: [],
          can_manage: true,
          synced_with: [],
        }),
    });
    await open(server, "/goals/g1");
    const marker = await screen.findByRole("button", {
      name: 'Cem, "Rapor yaz" nesnesini göremiyor; sahibinin onayını bekliyor.',
    });
    expect(
      screen.queryByText('Cem, "Rapor yaz" nesnesini göremiyor; sahibinin onayını bekliyor.'),
    ).toBeNull();
    await fireEvent.press(marker);
    expect(
      screen.getByText('Cem, "Rapor yaz" nesnesini göremiyor; sahibinin onayını bekliyor.'),
    ).toBeTruthy();
  });

  it("moves the dates from the pencil and reloads the progress (D7)", async () => {
    let current = goal();
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /goals/g1": () => json(200, current),
      "GET /goals/g1/progress": () => json(200, noProgress),
      "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      "PATCH /goals/g1": (call) => {
        current = { ...current, ...(call.body as Partial<Goal>) };
        return json(200, current);
      },
    });
    await open(server, "/goals/g1");
    expect(await screen.findByText("01.12.2026 – 31.12.2026")).toBeTruthy();
    const progressCalls = () =>
      server.calls.filter((call) => call.path.startsWith("/goals/g1/progress")).length;
    const before = progressCalls();

    await fireEvent.press(screen.getByRole("button", { name: "Tarihleri düzenle" }));
    expect(await screen.findByText("Hedefin tarihleri")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "20.11.2026");
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    expect(screen.getByText("Bitiş, başlangıçtan önce olamaz.")).toBeTruthy();
    expect(server.calls.some((call) => call.method === "PATCH")).toBe(false);

    await fireEvent.changeText(screen.getByLabelText("Bitiş"), "15.01.2027");
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    expect(await screen.findByText("01.12.2026 – 15.01.2027")).toBeTruthy();
    const patch = server.calls.find((call) => call.method === "PATCH");
    expect(patch?.body).toEqual({ end_date: "2027-01-15" });
    expect(patch?.headers["Idempotency-Key"] ?? patch?.headers["idempotency-key"]).toBeTruthy();
    await waitFor(() => {
      expect(progressCalls()).toBeGreaterThan(before);
    });
  });

  it("offers no pencil on a goal in the trash", async () => {
    await open(
      fakeServer({
        "GET /me": () => json(200, user),
        "GET /goals/g1": () => json(200, { ...goal(), item: { ...goalItem, deleted_at: at } }),
        "GET /goals/g1/progress": () => json(200, noProgress),
        "GET /items/filter": () => json(200, { items: [], next_cursor: null }),
      }),
      "/goals/g1",
    );
    expect(await screen.findByText("01.12.2026 – 31.12.2026")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Tarihleri düzenle" })).toBeNull();
  });

  it("does not reveal a goal it cannot see", async () => {
    await open(
      fakeServer({
        "GET /me": () => json(200, user),
        "GET /goals/g1": () => json(404, { error: { code: "not_found", message: "not found" } }),
      }),
      "/goals/g1",
    );
    expect(await screen.findByText(i18n.t("items.detail.notFound"))).toBeTruthy();
  });
});

describe("goal tags (E8, T7.5.2)", () => {
  it("shows the goal's tags and lets them be edited", async () => {
    const work = {
      id: "x1",
      name: "İş",
      team_id: null,
      color: null,
      created_at: at,
      updated_at: at,
    };
    await open(
      fakeServer({
        "GET /me": () => json(200, user),
        "GET /goals/g1": () => json(200, goal()),
        "GET /goals/g1/progress": () => json(200, noProgress),
        "GET /items/g1/tags": () => json(200, [work]),
      }),
      "/goals/g1",
    );
    expect(await screen.findByText("İş")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Etiketleri düzenle" })).toBeTruthy();
  });
});
