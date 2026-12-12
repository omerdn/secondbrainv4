import type { Item, RoutineDay, Today } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import {
  dayProgress,
  daysFrom,
  firstName,
  greetingOf,
  longDay,
  parseThreshold,
  percent,
  summaryOf,
} from "@/features/today/model";
import { itemPath } from "@/lib/items";
import { deviceTimeZone, todayIn } from "@/lib/dates";
import { i18n } from "@/lib/i18n";

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

const at = "2026-11-26T09:00:00Z";
const today = todayIn(deviceTimeZone());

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

const day = (done: number, target = 2): RoutineDay => ({
  date: today,
  scheduled: true,
  target,
  done,
  complete: done >= target,
});

const addDays = (base: string, delta: number) => {
  const d = new Date(`${base}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + delta);
  return d.toISOString().slice(0, 10);
};

const full = (): Today => ({
  today,
  routines: [{ item: item("r1", "routine", "Su iç"), timezone: "Europe/Istanbul", day: day(0) }],
  overdue: [{ item: item("t1", "task", "Rapor"), due_date: addDays(today, -2), done: 1, total: 3 }],
  upcoming: [{ item: item("t2", "task", "Sunum"), due_date: addDays(today, 1), done: 0, total: 1 }],
  goals: [
    {
      item: item("g1", "goal", "Kitap yılı"),
      start_date: "2026-11-01",
      end_date: "2026-12-31",
      actual: 0.3,
      expected: 0.4,
      pace: 0.75,
    },
  ],
  forgotten: [item("t3", "task", "Eski iş")],
  forgotten_days: 7,
  resume: [
    {
      item: item("k1", "tracker", "Gitar"),
      line: { text: "Barre'da kaldım", date: today },
    },
  ],
  session: {
    id: "s1",
    timer: {
      state: "paused",
      mode: "pomodoro",
      item_id: null,
      started_at: null,
      accumulated_ms: 10 * 60_000,
      planned_ms: 25 * 60_000,
    },
    server_time: new Date().toISOString(),
  },
});

const open = (server: ReturnType<typeof fakeServer>) =>
  renderApp(server.api, "/", { tokenStore: memoryTokenStore("t") });

beforeEach(async () => {
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("today helpers", () => {
  it("routes items by kind and formats numbers", () => {
    expect(itemPath("task", "a b")).toBe("/tasks?detail=task%3Aa%20b");
    expect(itemPath("page", "p")).toBe("/pages/p");
    expect(itemPath("notebook", "n")).toBe("/?detail=item%3An");
    expect(percent(0.756)).toBe(76);
    expect(percent(Number.NaN)).toBe(0);
    expect(daysFrom("2026-11-26", "2026-11-24")).toBe(-2);
    expect(daysFrom("2026-02-28", "2026-03-01")).toBe(1);
    expect(parseThreshold("10")).toBe(10);
    expect(parseThreshold("0")).toBeNull();
    expect(parseThreshold("366")).toBeNull();
  });

  it("greets by the hour and names the user by first name", () => {
    expect(greetingOf(4)).toBe("evening");
    expect(greetingOf(5)).toBe("morning");
    expect(greetingOf(12)).toBe("day");
    expect(greetingOf(18)).toBe("evening");
    expect(firstName("  Ömer Dindar ")).toBe("Ömer");
    expect(firstName("")).toBe("");
  });

  it("counts the day's progress and picks the summary", () => {
    const routine = (complete: boolean) => ({
      item: item("r", "routine", "R"),
      timezone: "Europe/Istanbul",
      day: { ...day(complete ? 2 : 0) },
    });
    const late = { item: item("t", "task", "T"), due_date: today, done: 0, total: 1 };
    expect(dayProgress({ routines: [routine(true), routine(false)], overdue: [late] })).toEqual({
      done: 1,
      total: 3,
    });
    expect(summaryOf({ routines: [routine(false)], overdue: [late] }).kind).toBe("both");
    expect(summaryOf({ routines: [routine(false)], overdue: [] }).kind).toBe("routines");
    expect(summaryOf({ routines: [], overdue: [late] }).kind).toBe("tasks");
    expect(summaryOf({ routines: [routine(true)], overdue: [] }).kind).toBe("done");
    expect(summaryOf({ routines: [], overdue: [] }).kind).toBe("empty");
  });

  it("writes the long day with the catalog names", () => {
    const weekdays = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
    const months = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos"];
    expect(longDay("2026-12-11", weekdays, [...months, "Eylül", "Ekim", "Kasım", "Aralık"])).toBe(
      "Cuma, 11 Aralık",
    );
  });
});

describe("today screen (H1-H7)", () => {
  it("shows every section", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, full()),
    });
    await open(server);
    expect(await screen.findByText("Bugünün rutinleri")).toBeTruthy();
    expect(screen.getByText(/^(Günaydın|İyi günler|İyi akşamlar), Ali$/)).toBeTruthy();
    expect(
      screen.getByText("Bugün seni 1 rutin ve 1 geciken görev bekliyor. Küçük bir adımla başla."),
    ).toBeTruthy();
    expect(screen.getByLabelText("Bugünün ilerlemesi: 2 işten 0 tamamlandı")).toBeTruthy();
    expect(screen.getByText("Su iç")).toBeTruthy();
    expect(screen.getByText("0 / 2 bugün")).toBeTruthy();
    expect(screen.getByLabelText("2 tekrardan 0 yapıldı")).toBeTruthy();
    expect(screen.getByText("Önce bunu hallet")).toBeTruthy();
    expect(screen.getByText("1 görev bekliyor")).toBeTruthy();
    expect(screen.getByText("2 gün önce bitecekti · 1/3 alt adım")).toBeTruthy();
    expect(screen.getByText("Yarın bitecek · 0/1 alt adım")).toBeTruthy();
    expect(screen.getByText("Gerçekleşen %30 · tempo %75")).toBeTruthy();
    expect(screen.getByText("Barre'da kaldım · bugün")).toBeTruthy();
    expect(screen.getByText("7 gündür dokunulmayanlar")).toBeTruthy();
    expect(screen.getByText("Eski iş")).toBeTruthy();
    expect(screen.getByLabelText("Açık çalışma oturumu")).toBeTruthy();
    expect(screen.getByTestId("session-glance-clock")).toHaveTextContent("15:00");
    expect(server.calls.find((c) => c.path.startsWith("/today"))?.path).toBe(
      `/today?today=${today}`,
    );
  });

  it("shows empty sections and hides overdue when there is none", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () =>
        json(200, {
          ...full(),
          routines: [],
          overdue: [],
          upcoming: [],
          goals: [],
          forgotten: [],
          resume: [],
          session: null,
        }),
    });
    await open(server);
    expect(await screen.findByText("Bugün planlı rutin yok.")).toBeTruthy();
    expect(screen.queryByText("Önce bunu hallet")).toBeNull();
    expect(screen.getByText("Önümüzdeki 7 gün sakin")).toBeTruthy();
    expect(screen.getByText("Küçük bir görev planlamak için iyi bir zaman.")).toBeTruthy();
    expect(screen.getByText("Şu an süren bir hedefin yok")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Hedef oluştur" })).toBeTruthy();
    expect(screen.getByText("Unutulan bir şey yok.")).toBeTruthy();
    expect(screen.getByText("Bugün için planlı bir şey yok. Sakin bir gün.")).toBeTruthy();
    expect(screen.queryByLabelText("Açık çalışma oturumu")).toBeNull();
    // No session open: Today offers to start one (H6).
    expect(screen.getByText("Odaklanmaya hazır mısın?")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Oturumu başlat" })).toBeTruthy();
  });

  it("says a task due yesterday was due yesterday (UX15)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () =>
        json(200, {
          ...full(),
          overdue: [
            { item: item("t1", "task", "Rapor"), due_date: addDays(today, -1), done: 0, total: 1 },
          ],
        }),
    });
    await open(server);
    expect(await screen.findByText("Dün bitecekti · 0/1 alt adım")).toBeTruthy();
    expect(screen.getByText("Dünden kaldı")).toBeTruthy();
  });

  it("moves an overdue task to today or postpones it a day (H2)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, full()),
      "PATCH /tasks/t1": () => json(200, {}),
    });
    await open(server);
    await fireEvent.press(
      await screen.findByRole("button", { name: "Rapor görevini bugüne taşı" }),
    );
    await waitFor(() => {
      expect(server.calls.find((c) => c.method === "PATCH")?.body).toEqual({ due_date: today });
    });
    await fireEvent.press(screen.getByRole("button", { name: "Rapor görevini bir gün ertele" }));
    await waitFor(() => {
      expect(server.calls.filter((c) => c.method === "PATCH")[1]?.body).toEqual({
        due_date: addDays(today, 1),
      });
    });
  });

  it("opens the new task window with the quick add text as its title (H7)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, full()),
    });
    await open(server);
    const field = await screen.findByLabelText("Hızlı ekle");
    expect(screen.queryByText("Yeni görev")).toBeNull();
    await fireEvent.changeText(field, "  #iş Raporu gönder  ");
    await fireEvent(field, "submitEditing");
    expect(await screen.findByText("Yeni görev")).toBeTruthy();
    // Nothing is parsed: the text is the title as typed, only trimmed.
    expect(screen.getByDisplayValue("#iş Raporu gönder")).toBeTruthy();
    expect(screen.getByLabelText("Hızlı ekle").props.value).toBe("");
  });

  it("marks and unmarks a routine right on the screen (H1)", async () => {
    let done = 0;
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, full()),
      "POST /routines/r1/completions": () => {
        done += 1;
        return json(200, day(done));
      },
      "DELETE /routines/r1/completions": () => {
        done -= 1;
        return json(200, day(done));
      },
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Su iç: bir tekrar ekle" }));
    expect(await screen.findByText("1 / 2 bugün")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Su iç: bir tekrar ekle" }));
    expect(await screen.findByText("2 / 2 · tamam")).toBeTruthy();
    expect(server.calls.find((c) => c.method === "POST")?.body).toEqual({ date: today });
    await fireEvent.press(screen.getByRole("button", { name: "Su iç işaretini geri al" }));
    expect(await screen.findByText("1 / 2 bugün")).toBeTruthy();
    expect(server.calls.find((c) => c.method === "DELETE")?.path).toBe(
      `/routines/r1/completions?date=${today}`,
    );
  });

  it("completes a late task from its ring and brings it back (G3a, T7.8.17)", async () => {
    const step = (id: string, done: boolean) => ({
      id,
      task_id: "t1",
      title: id,
      position: 0,
      done_at: done ? "2026-12-12T09:00:00Z" : null,
      done_by: null,
      assignee_ids: [],
    });
    const open2 = new Set(["s2", "s3"]);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, { ...full(), ...(open2.size === 0 ? { overdue: [] } : {}) }),
      "GET /tasks/t1": () =>
        json(200, {
          item: item("t1", "task", "Rapor"),
          subtasks: ["s1", "s2", "s3"].map((id) => step(id, !open2.has(id))),
        }),
      ...Object.fromEntries(
        ["s2", "s3"].flatMap((id) => [
          [
            `POST /tasks/t1/subtasks/${id}/complete`,
            () => {
              open2.delete(id);
              return json(200, step(id, true));
            },
          ],
          [
            `POST /tasks/t1/subtasks/${id}/reopen`,
            () => {
              open2.add(id);
              return json(200, step(id, false));
            },
          ],
        ]),
      ),
    });
    await open(server);
    const ring = { name: '"Rapor" görevini tamamla' };
    await fireEvent.press(await screen.findByRole("checkbox", ring));
    expect(await screen.findByText('"Rapor" tamamlandı.')).toBeTruthy();
    // The row is gone; the notice still brings it back, without touching s1.
    await waitFor(() => {
      expect(screen.queryByRole("checkbox", ring)).toBeNull();
    });
    await fireEvent.press(screen.getByRole("button", { name: "Geri al" }));
    expect(await screen.findByRole("checkbox", ring)).toBeTruthy();
    expect([...open2]).toEqual(["s2", "s3"]);
    expect(server.calls.some((c) => c.path.includes("/s1/"))).toBe(false);
  });

  it("changes the forgotten threshold (H4)", async () => {
    let days = 7;
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, { ...full(), forgotten_days: days }),
      "PUT /today/preferences": (call) => {
        days = (call.body as { forgotten_days: number }).forgotten_days;
        return json(200, { forgotten_days: days });
      },
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Süreyi değiştir" }));
    await fireEvent.changeText(screen.getByLabelText("Gün"), "0");
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    expect(screen.getByText("1 ile 365 arasında bir tam sayı gir.")).toBeTruthy();
    await fireEvent.changeText(screen.getByLabelText("Gün"), "14");
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    expect(await screen.findByText("14 gündür dokunulmayanlar")).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.find((c) => c.method === "PUT")?.body).toEqual({ forgotten_days: 14 });
    });
  });

  it("opens an item from a list", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /today": () => json(200, full()),
      "GET /items/g1": () => json(200, item("g1", "goal", "Kitap yılı")),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("link", { name: "Kitap yılı" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path.startsWith("/goals/g1"))).toBe(true);
    });
  });
});
