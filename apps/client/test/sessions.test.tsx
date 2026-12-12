import { useWindowDimensions } from "react-native";
import type {
  Item,
  SessionStats,
  SessionSummary,
  SessionTimer,
  WorkSession,
} from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";

import {
  barShare,
  clockFace,
  clockOffset,
  formatClock,
  hoursAndMinutes,
  invitable,
  lastWeek,
  parseMinutes,
  participantName,
  presetStart,
  rangeOf,
  segmentLog,
  clockTime,
} from "@/features/sessions/model";
import { i18n } from "@/lib/i18n";
import { endAlert } from "@/features/sessions/endAlert";

jest.mock("@/features/sessions/endAlert", () => ({
  endAlert: {
    supported: true,
    permission: jest.fn(() => Promise.resolve("default")),
    requestPermission: jest.fn(() => Promise.resolve("granted")),
    prime: jest.fn(),
    notify: jest.fn(),
    ring: jest.fn(),
  },
}));

import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

const T0 = Date.parse("2026-11-26T09:00:00Z");
const iso = (ms: number) => new Date(ms).toISOString();
const MIN = 60_000;
const pomodoro = { work_ms: 25 * MIN, short_break_ms: 5 * MIN, long_break_ms: 15 * MIN };

const stopped: SessionTimer = {
  state: "stopped",
  mode: null,
  item_id: null,
  started_at: null,
  accumulated_ms: 0,
  planned_ms: null,
};

const item = (id: string, kind: string, title: string): Item => ({
  id,
  kind,
  title,
  description: null,
  owner: { type: "user", user_id: "u1" },
  created_by: "u1",
  created_at: iso(T0),
  updated_at: iso(T0),
  last_touched_at: iso(T0),
  archived_at: null,
  team_visibility: null,
  deleted_at: null,
});

const session = (timer: SessionTimer, extra: Partial<WorkSession> = {}): WorkSession => ({
  id: "s1",
  open: true,
  shared: false,
  created_by: "u1",
  participants: ["u1"],
  timer,
  pomodoro,
  segments: [],
  created_at: iso(T0),
  closed_at: null,
  server_time: new Date().toISOString(),
  ...extra,
});

describe("timer arithmetic (ARCHITECTURE §11)", () => {
  it("counts down from the server's clock, not the device's", () => {
    // The device is 2 minutes behind the server.
    const offset = clockOffset(iso(T0 + 10 * MIN), T0 + 8 * MIN);
    expect(offset).toBe(2 * MIN);
    const timer: SessionTimer = {
      state: "running",
      mode: "pomodoro",
      item_id: null,
      started_at: iso(T0),
      accumulated_ms: 3 * MIN,
      planned_ms: 25 * MIN,
    };
    const face = clockFace(timer, T0 + 8 * MIN + offset);
    expect(face).toEqual({ ms: 12 * MIN, countdown: true, overtime: false, overMs: 0 });
    expect(formatClock(face.ms, true)).toBe("12:00");
    // Past the plan: zero and overtime, never negative; how far past is kept (W8).
    expect(clockFace(timer, T0 + 40 * MIN)).toEqual({
      ms: 0,
      countdown: true,
      overtime: true,
      overMs: 18 * MIN,
    });
  });

  it("counts up for the stopwatch and freezes while paused", () => {
    const running: SessionTimer = {
      state: "running",
      mode: "stopwatch",
      item_id: null,
      started_at: iso(T0),
      accumulated_ms: 0,
      planned_ms: null,
    };
    expect(formatClock(clockFace(running, T0 + 65 * MIN + 5_000).ms)).toBe("1:05:05");
    const paused = { ...running, state: "paused" as const, started_at: null, accumulated_ms: MIN };
    expect(clockFace(paused, T0 + 99 * MIN).ms).toBe(MIN);
  });

  it("maps presets to start commands and checks lengths (W2)", () => {
    expect(presetStart("pomodoro", pomodoro)).toEqual({ mode: "pomodoro", planned_ms: 25 * MIN });
    expect(presetStart("longBreak", pomodoro)).toEqual({ mode: "break", planned_ms: 15 * MIN });
    expect(presetStart("stopwatch", pomodoro)).toEqual({ mode: "stopwatch" });
    expect(presetStart("break", pomodoro)).toEqual({ mode: "break" });
    expect(parseMinutes(" 25 ")).toBe(25);
    expect(parseMinutes("0")).toBeNull();
    expect(parseMinutes("241")).toBeNull();
    expect(parseMinutes("2.5")).toBeNull();
  });

  it("lists each segment's start, pause, resume and stop times and its paused minutes (W4)", () => {
    const stopped: SessionTimer = {
      state: "stopped",
      mode: "stopwatch",
      item_id: null,
      started_at: null,
      accumulated_ms: 0,
      planned_ms: null,
    };
    const [entry] = segmentLog(
      [
        {
          id: "a",
          mode: "stopwatch",
          item_id: null,
          started_at: iso(T0),
          ended_at: iso(T0 + 30 * MIN),
          active_ms: 15 * MIN,
          pauses: [
            { paused_at: iso(T0 + 10 * MIN), resumed_at: iso(T0 + 15 * MIN) },
            { paused_at: iso(T0 + 20 * MIN), resumed_at: null },
          ],
        },
      ],
      stopped,
      T0 + 60 * MIN,
    );
    expect(entry?.minutes).toBe(15);
    expect(entry?.pausedMinutes).toBe(15);
    expect(entry?.events.map((e) => [e.kind, e.at])).toEqual([
      ["start", iso(T0)],
      ["pause", iso(T0 + 10 * MIN)],
      ["resume", iso(T0 + 15 * MIN)],
      ["pause", iso(T0 + 20 * MIN)],
      ["stop", iso(T0 + 30 * MIN)],
    ]);
    expect(clockTime("2026-12-10T09:05:00")).toBe("09:05");
  });

  it("logs segments with the open one as of now (W4)", () => {
    const timer: SessionTimer = {
      state: "running",
      mode: "pomodoro",
      item_id: "i2",
      started_at: iso(T0 + 50 * MIN),
      accumulated_ms: 0,
      planned_ms: 25 * MIN,
    };
    const log = segmentLog(
      [
        {
          id: "a",
          mode: "stopwatch",
          item_id: "i1",
          started_at: iso(T0),
          ended_at: iso(T0 + 45 * MIN),
          active_ms: 45 * MIN,
          pauses: [],
        },
        {
          id: "b",
          mode: "break",
          item_id: null,
          started_at: iso(T0 + 45 * MIN),
          ended_at: iso(T0 + 50 * MIN),
          active_ms: 5 * MIN,
          pauses: [],
        },
        {
          id: "c",
          mode: "pomodoro",
          item_id: "i2",
          started_at: iso(T0 + 50 * MIN),
          ended_at: null,
          active_ms: 0,
          pauses: [],
        },
      ],
      timer,
      T0 + 60 * MIN,
    );
    expect(log.map((e) => [e.minutes, e.current])).toEqual([
      [45, false],
      [5, false],
      [10, true],
    ]);
  });
});

jest.mock("react-native/Libraries/Utilities/useWindowDimensions", () => ({
  __esModule: true,
  default: jest.fn(),
}));

const setWidth = (width: number) => {
  jest.mocked(useWindowDimensions).mockReturnValue({ width, height: 900, scale: 2, fontScale: 1 });
};

const open = (server: ReturnType<typeof fakeServer>, path = "/session?personal=1") =>
  renderApp(server.api, path, { tokenStore: memoryTokenStore("t") });

beforeEach(async () => {
  setWidth(750);
  resetCredentials();
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("session screen (W1-W4)", () => {
  it("opens a session with the chosen length and starts its first slice at once (W1-W3)", async () => {
    const running: SessionTimer = {
      state: "running",
      mode: "pomodoro",
      item_id: null,
      started_at: new Date().toISOString(),
      accumulated_ms: 0,
      planned_ms: 50 * MIN,
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "POST /sessions": () => json(200, session(stopped)),
      "POST /sessions/s1/timer": () => json(200, session(running)),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("radio", { name: "50 dakika" }));
    await fireEvent.press(screen.getByRole("button", { name: "50 dakikalık oturumu başlat" }));
    expect(await screen.findByRole("button", { name: "Duraklat" })).toBeTruthy();
    const posts = server.calls.filter((c) => c.method === "POST");
    expect(posts[0]?.body).toEqual({
      pomodoro: { work_ms: 50 * MIN, short_break_ms: 5 * MIN, long_break_ms: 15 * MIN },
    });
    expect(posts[1]?.body).toEqual({ command: "start", mode: "pomodoro", planned_ms: 50 * MIN });
    // The two calls are one action: each carries its own key, the second derived from the first.
    const key = (call: (typeof posts)[number] | undefined) =>
      Object.entries(call?.headers ?? {}).find(
        ([name]) => name.toLowerCase() === "idempotency-key",
      )?.[1];
    expect(key(posts[1])).toBe(`${key(posts[0]) ?? ""}-start`);
  });

  it("starts an open-ended session as a stopwatch on the chosen item (W2, W3)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "POST /sessions": () => json(200, session(stopped)),
      "POST /sessions/s1/timer": () =>
        json(
          200,
          session({
            ...stopped,
            state: "running",
            mode: "stopwatch",
            started_at: new Date().toISOString(),
          }),
        ),
      "GET /items/filter": () =>
        json(200, { items: [item("i1", "task", "Rapor")], next_cursor: null }),
      "GET /items/i1": () => json(200, item("i1", "task", "Rapor")),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("radio", { name: "Serbest, süre sınırı yok" }));
    await fireEvent.press(screen.getByRole("button", { name: "Nesne seç" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Görev: Rapor" }));
    expect(await screen.findByText("Rapor")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Serbest oturumu başlat" }));
    await screen.findByRole("button", { name: "Duraklat" });
    const start = server.calls.filter((c) => c.method === "POST")[1];
    expect(start?.body).toEqual({ command: "start", mode: "stopwatch", item_id: "i1" });
  });

  it("starts on the item it was opened for, e.g. from a task's panel (W3, T7.8.15)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "POST /sessions": () => json(200, session(stopped)),
      "POST /sessions/s1/timer": () =>
        json(200, session({ ...stopped, state: "running", started_at: new Date().toISOString() })),
      "GET /items/i1": () => json(200, item("i1", "task", "Rapor")),
    });
    await open(server, "/session?personal=1&item=i1");
    expect(await screen.findByText("Rapor")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "25 dakikalık oturumu başlat" }));
    await screen.findByRole("button", { name: "Duraklat" });
    const start = server.calls.filter((c) => c.method === "POST")[1];
    expect(start?.body).toMatchObject({ command: "start", item_id: "i1" });
  });

  it("leaves focus mode when the slice ends, so the next start opens on the screen", async () => {
    const running = (): SessionTimer => ({
      state: "running",
      mode: "pomodoro",
      item_id: null,
      started_at: new Date().toISOString(),
      accumulated_ms: 0,
      planned_ms: 25 * MIN,
    });
    let timer = running();
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => json(200, session(timer)),
      "POST /sessions/s1/timer": () => {
        timer = timer.state === "running" ? stopped : running();
        return json(200, session(timer));
      },
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Odak modu" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Bitir" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Başlat" }));
    await screen.findByRole("button", { name: "Duraklat" });
    expect(screen.queryByText("Üzerinde çalıştığın")).toBeNull();
  });

  it("shows the running slice in focus mode and pauses it from there", async () => {
    const now = Date.now();
    const running: SessionTimer = {
      state: "running",
      mode: "pomodoro",
      item_id: null,
      started_at: iso(now - 5 * MIN),
      accumulated_ms: 0,
      planned_ms: 25 * MIN,
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => json(200, session(running, { server_time: iso(now) })),
      "POST /sessions/s1/timer": () =>
        json(
          200,
          session({ ...running, state: "paused", started_at: null, accumulated_ms: 5 * MIN }),
        ),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Odak modu" }));
    expect(await screen.findByText("Üzerinde çalıştığın")).toBeTruthy();
    expect(screen.getByText("kaldı · Pomodoro")).toBeTruthy();
    const pauses = screen.getAllByRole("button", { name: "Duraklat" });
    await fireEvent.press(pauses[pauses.length - 1]!);
    expect(await screen.findAllByRole("button", { name: "Devam et" })).not.toHaveLength(0);
    expect(server.calls.find((c) => c.method === "POST")?.body).toEqual({ command: "pause" });
    await fireEvent.press(screen.getByRole("button", { name: "Pencereyi küçült, oturum sürsün" }));
    await waitFor(() => {
      expect(screen.queryByText("Üzerinde çalıştığın")).toBeNull();
    });
  });

  it("shows the remaining time from the server's state after a reload", async () => {
    const now = Date.now();
    const running: SessionTimer = {
      state: "running",
      mode: "pomodoro",
      item_id: "i1",
      started_at: iso(now - 10 * MIN),
      accumulated_ms: 0,
      planned_ms: 25 * MIN,
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () =>
        json(
          200,
          session(running, {
            server_time: iso(now),
            segments: [
              {
                id: "a",
                mode: "break",
                item_id: null,
                started_at: iso(now - 15 * MIN),
                ended_at: iso(now - 10 * MIN),
                active_ms: 5 * MIN,
                pauses: [],
              },
              {
                id: "b",
                mode: "pomodoro",
                item_id: "i1",
                started_at: iso(now - 10 * MIN),
                ended_at: null,
                active_ms: 0,
                pauses: [],
              },
            ],
          }),
        ),
      "GET /items/i1": () => json(200, item("i1", "task", "Rapor")),
      "POST /sessions/s1/timer": () =>
        json(
          200,
          session({ ...running, state: "paused", started_at: null, accumulated_ms: 10 * MIN }),
        ),
    });
    await open(server);
    const clock = await screen.findByLabelText("Süre");
    expect(clock).toHaveTextContent(/^1[45]:\d\d$/);
    expect(await screen.findByText("10 dk · Rapor · sürüyor")).toBeTruthy();
    expect(screen.getByText("5 dk mola")).toBeTruthy();
    // Running: the item cannot change until paused (W3).
    expect(screen.getByRole("button", { name: "Değiştir" })).toBeDisabled();
    await fireEvent.press(screen.getByRole("button", { name: "Duraklat" }));
    expect(await screen.findByRole("button", { name: "Devam et" })).toBeTruthy();
    expect(screen.getByLabelText("Süre")).toHaveTextContent("15:00");
    expect(server.calls.find((c) => c.method === "POST")?.body).toEqual({ command: "pause" });
  });

  it("starts every mode with its planned time (W2)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => json(200, session(stopped)),
      "POST /sessions/s1/timer": (call) => {
        const body = call.body as { mode: "pomodoro" | "stopwatch" | "break"; planned_ms?: number };
        return json(
          200,
          session({
            state: "running",
            mode: body.mode,
            item_id: null,
            started_at: new Date().toISOString(),
            accumulated_ms: 0,
            planned_ms: body.planned_ms ?? null,
          }),
        );
      },
    });
    await open(server);
    // Stopped: the clock shows what the chosen preset would count.
    expect(await screen.findByLabelText("Süre")).toHaveTextContent("25:00");
    await fireEvent.press(screen.getByRole("radio", { name: "Uzun mola" }));
    expect(screen.getByLabelText("Süre")).toHaveTextContent("15:00");
    await fireEvent.press(screen.getByRole("radio", { name: "Kronometre" }));
    expect(screen.getByLabelText("Süre")).toHaveTextContent("00:00");
    await fireEvent.press(screen.getByRole("button", { name: "Başlat" }));
    expect(await screen.findByRole("button", { name: "Duraklat" })).toBeTruthy();
    expect(screen.getByLabelText("Süre")).toHaveTextContent(/^00:0\d$/);
    expect(server.calls.at(-1)?.body).toEqual({ command: "start", mode: "stopwatch" });
  });

  it("switches the item while paused and closes the session (W1, W3)", async () => {
    const paused: SessionTimer = {
      state: "paused",
      mode: "stopwatch",
      item_id: null,
      started_at: null,
      accumulated_ms: 5 * MIN,
      planned_ms: null,
    };
    let closed = false;
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () =>
        closed
          ? json(404, { error: { code: "not_found", message: "x" } })
          : json(200, session(paused)),
      "GET /friends": () => json(200, []),
      "GET /sessions/shared": () => json(200, []),
      "GET /sessions/invitations": () => json(200, []),
      "GET /items/filter": () =>
        json(200, { items: [item("i1", "task", "Gitar kursu")], next_cursor: null }),
      "GET /items/i1": () => json(200, item("i1", "task", "Gitar kursu")),
      "POST /sessions/s1/timer": () =>
        json(200, session({ ...paused, item_id: "i1", accumulated_ms: 0 })),
      "POST /sessions/s1/close": () => {
        closed = true;
        return json(200, session(stopped, { open: false }));
      },
    });
    await open(server);
    expect(await screen.findByText("Bağlı nesne yok")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Nesne seç" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Görev: Gitar kursu" }));
    expect(await screen.findByText("Gitar kursu")).toBeTruthy();
    expect(server.calls.find((c) => c.path === "/sessions/s1/timer")?.body).toEqual({
      command: "switch_item",
      item_id: "i1",
    });
    await fireEvent.press(screen.getByRole("button", { name: "Oturumu kapat" }));
    // Closed: back to the list of open sessions (W10).
    expect(await screen.findByRole("button", { name: "Kişisel oturum başlat" })).toBeTruthy();
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/sessions/s1/close")).toBe(true);
    });
  });
});

describe("countdown end and settings (W2, W8)", () => {
  const over = (startedMinAgo: number): SessionTimer => ({
    state: "running",
    mode: "pomodoro",
    item_id: null,
    started_at: iso(Date.now() - startedMinAgo * MIN),
    accumulated_ms: 0,
    planned_ms: 25 * MIN,
  });

  it("shows the time past zero when the session keeps counting", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () =>
        json(
          200,
          session(over(28), {
            server_time: iso(Date.now()),
            pomodoro: {
              work_ms: 25 * MIN,
              short_break_ms: 5 * MIN,
              long_break_ms: 15 * MIN,
              on_end: "continue",
            },
          }),
        ),
    });
    await open(server);
    expect(await screen.findByLabelText("Süre")).toHaveTextContent(/^\+03:0\d$/);
    expect(screen.getByText("Süre doldu · +3 dk")).toBeTruthy();
  });

  it("reads the session again at zero when it stops there", async () => {
    let reads = 0;
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => {
        reads += 1;
        return json(
          200,
          reads === 1
            ? session(over(26), { server_time: iso(Date.now()) })
            : session(stopped, { server_time: iso(Date.now()) }),
        );
      },
    });
    await open(server);
    // The server has stopped it: the clock shows the next start, not a frozen zero.
    await waitFor(() => {
      expect(reads).toBeGreaterThan(1);
    });
    expect(await screen.findByRole("button", { name: "Başlat" })).toBeTruthy();
    expect(screen.queryByText("Süre doldu.")).toBeNull();
  });

  it("notifies once when the countdown ends and rings only when this device asks (W9)", async () => {
    jest.mocked(endAlert.notify).mockClear();
    jest.mocked(endAlert.ring).mockClear();
    const almost: SessionTimer = {
      ...over(0),
      started_at: iso(Date.now() - 25 * MIN + 1500),
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () =>
        json(
          200,
          session(almost, {
            server_time: iso(Date.now()),
            pomodoro: { ...pomodoro, on_end: "continue" },
          }),
        ),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Oturum ayarları" }));
    expect(screen.getByRole("button", { name: "Bildirimlere izin ver" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("switch", { name: "Bitince zil çal" }));
    // Turning it on plays it once, from the tap.
    expect(endAlert.prime).toHaveBeenCalled();
    expect(endAlert.ring).toHaveBeenCalledTimes(1);
    await waitFor(
      () => {
        expect(endAlert.notify).toHaveBeenCalledWith("Pomodoro bitti", "Süre doldu.");
      },
      { timeout: 4000 },
    );
    expect(endAlert.ring).toHaveBeenCalledTimes(2);
    expect(endAlert.notify).toHaveBeenCalledTimes(1);
  }, 10_000);

  it("changes the lengths and the end behavior mid-session", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => json(200, session(stopped)),
      "PATCH /sessions/s1": (call) =>
        json(
          200,
          session(stopped, {
            pomodoro: (call.body as { pomodoro: WorkSession["pomodoro"] }).pomodoro,
          }),
        ),
    });
    await open(server);
    await fireEvent.press(await screen.findByRole("button", { name: "Oturum ayarları" }));
    await fireEvent.changeText(screen.getAllByLabelText("Çalışma (dk)").at(-1)!, "50");
    await fireEvent.press(screen.getByRole("radio", { name: "Saymaya devam et" }));
    await fireEvent.press(screen.getByRole("button", { name: "Kaydet" }));
    await waitFor(() => {
      expect(server.calls.find((c) => c.method === "PATCH")?.body).toEqual({
        pomodoro: {
          work_ms: 50 * MIN,
          short_break_ms: 5 * MIN,
          long_break_ms: 15 * MIN,
          on_end: "continue",
        },
      });
    });
    // The next pomodoro is 50 minutes.
    await waitFor(() => {
      expect(screen.getByRole("timer", { name: "Süre" })).toHaveTextContent("50:00");
    });
  });
});

describe("statistics arithmetic (W5)", () => {
  it("splits totals, ranges and bars", () => {
    expect(hoursAndMinutes(80 * MIN + 59_000)).toEqual({ hours: 1, minutes: 20 });
    expect(hoursAndMinutes(-5)).toEqual({ hours: 0, minutes: 0 });
    expect(rangeOf("2026-11-26", 7)).toEqual({ from: "2026-11-20", to: "2026-11-26" });
    expect(rangeOf("2026-03-01", 30)).toEqual({ from: "2026-01-31", to: "2026-03-01" });
    // The Trackers page's work time card: seven days, the quiet ones at zero.
    const week = lastWeek("2026-12-12", [{ date: "2026-12-10", work_ms: 5 }]);
    expect(week.map((day) => day.date)).toEqual([
      "2026-12-06",
      "2026-12-07",
      "2026-12-08",
      "2026-12-09",
      "2026-12-10",
      "2026-12-11",
      "2026-12-12",
    ]);
    expect(week.map((day) => day.work_ms)).toEqual([0, 0, 0, 0, 5, 0, 0]);
    expect(barShare(30, 60)).toBe(0.5);
    expect(barShare(30, 0)).toBe(0);
  });
});

const summary = (id: string, created: number, open = false): SessionSummary => ({
  id,
  open,
  created_at: iso(created),
  closed_at: open ? null : iso(created + 60 * MIN),
  work_ms: 50 * MIN,
  break_ms: 10 * MIN,
  segments: 3,
});

describe("statistics beside the session (W5, T7.6.14)", () => {
  it("shows daily and per-item totals and pages through the history", async () => {
    setWidth(1280);
    const stats = (from: string, to: string): SessionStats => ({
      from,
      to,
      days: [
        { date: from, work_ms: 0, break_ms: 0 },
        { date: to, work_ms: 95 * MIN, break_ms: 5 * MIN },
      ],
      items: [
        { item_id: "i1", work_ms: 45 * MIN },
        { item_id: "hidden", work_ms: 25 * MIN },
        { item_id: null, work_ms: 25 * MIN },
        { item_id: "i2", work_ms: 20_000 },
      ],
      work_ms: 95 * MIN,
      break_ms: 5 * MIN,
    });
    const firstPage = Array.from({ length: 50 }, (_, i) =>
      summary(`s${i}`, T0 - i * 3_600_000, i === 0),
    );
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/stats": (call) => {
        const query = new URL(`http://x${call.path}`).searchParams;
        return json(200, stats(query.get("from") ?? "", query.get("to") ?? ""));
      },
      "GET /sessions/stats/items": (call) => {
        const scope = new URL(`http://x${call.path}`).searchParams.get("scope");
        return json(200, {
          scope,
          items:
            scope === "all"
              ? [{ item_id: "i1", work_ms: 300 * MIN, sessions: 8, average_ms: 37 * MIN + 30_000 }]
              : [
                  { item_id: "i1", work_ms: 45 * MIN, sessions: 2, average_ms: 22 * MIN + 30_000 },
                  { item_id: "hidden", work_ms: 25 * MIN, sessions: 1, average_ms: 25 * MIN },
                  { item_id: null, work_ms: 25 * MIN, sessions: 1, average_ms: 25 * MIN },
                  { item_id: "i2", work_ms: 20_000, sessions: 1, average_ms: 20_000 },
                ],
        });
      },
      "GET /sessions": (call) =>
        json(
          200,
          call.path.includes("before=") ? [summary("old", T0 - 99 * 3_600_000)] : firstPage,
        ),
      "GET /items/i1": () => json(200, item("i1", "task", "Gitar kursu")),
      "GET /items/i2": () => json(200, item("i2", "task", "Rapor")),
      "GET /items/hidden": () => json(404, { error: { code: "not_found", message: "not_found" } }),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /sessions/shared": () => json(200, []),
    });
    // The old statistics link lands on the session screen, where the widgets are.
    await renderApp(server.api, "/session/stats", { tokenStore: memoryTokenStore("t") });
    await waitFor(() => {
      expect(screen).toHavePathname("/session");
    });
    expect(await screen.findByLabelText("Toplam çalışma")).toHaveTextContent("1 sa 35 dk");
    expect(screen.getByLabelText("Toplam mola")).toHaveTextContent("5 dk");
    // W5: per item this week by default: total, sessions and the average per session.
    expect(
      await screen.findByLabelText("Gitar kursu: 45 dk, 2 oturum · ortalama 22 dk"),
    ).toBeTruthy();
    // An item the caller cannot see stays unnamed; time on no item is shown apart.
    expect(screen.getByLabelText("Nesne: 25 dk, 1 oturum · ortalama 25 dk")).toBeTruthy();
    expect(screen.getByLabelText("Nesnesiz: 25 dk, 1 oturum · ortalama 25 dk")).toBeTruthy();
    expect(
      await screen.findByLabelText("Rapor: 1 dk'dan az, 1 oturum · ortalama 1 dk'dan az"),
    ).toBeTruthy();
    await fireEvent.press(screen.getByRole("radio", { name: "Tümü" }));
    expect(
      await screen.findByLabelText("Gitar kursu: 5 sa 0 dk, 8 oturum · ortalama 37 dk"),
    ).toBeTruthy();
    expect(server.calls.some((c) => c.path === "/sessions/stats/items?scope=all")).toBe(true);
    const statsCall = server.calls.find((c) => c.path.startsWith("/sessions/stats?"));
    const from = new URL(`http://x${statsCall?.path ?? ""}`).searchParams.get("from") ?? "";
    const to = new URL(`http://x${statsCall?.path ?? ""}`).searchParams.get("to") ?? "";
    expect(rangeOf(to, 7).from).toBe(from);

    await fireEvent.press(screen.getByRole("radio", { name: "Son 30 gün" }));
    await waitFor(() => {
      const last = server.calls.filter((c) => c.path.startsWith("/sessions/stats?")).at(-1);
      expect(last?.path).toContain(`from=${rangeOf(to, 30).from}`);
    });

    expect(await screen.findAllByText("50 dk çalışma · 10 dk mola · 3 dilim")).toHaveLength(50);
    await fireEvent.press(screen.getByRole("button", { name: "Daha eski oturumlar" }));
    await waitFor(() => {
      expect(screen.getAllByText("50 dk çalışma · 10 dk mola · 3 dilim")).toHaveLength(51);
    });
    expect(server.calls.find((c) => c.path.includes("before="))?.path).toContain(
      `before=${encodeURIComponent(iso(T0 - 49 * 3_600_000))}`,
    );
    expect(screen.queryByRole("button", { name: "Daha eski oturumlar" })).toBeNull();
  });

  it("sits in a column that folds away and stays folded", async () => {
    setWidth(1280);
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/stats": () =>
        json(200, {
          from: "2026-11-20",
          to: "2026-11-26",
          days: [],
          items: [],
          work_ms: 0,
          break_ms: 0,
        }),
      "GET /sessions/stats/items": () => json(200, { scope: "week", items: [] }),
      "GET /sessions": () => json(200, []),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /sessions/shared": () => json(200, []),
    });
    await open(server);
    expect(await screen.findByText("Bu aralıkta çalışma yok.")).toBeTruthy();
    expect(screen.getByText("Henüz oturum yok.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Geçmiş ve istatistik" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Geçmiş ve istatistiği gizle" }));
    expect(screen.queryByTestId("session-widgets")).toBeNull();
    expect(globalThis.localStorage?.getItem("pref.session.widgets.collapsed") ?? "true").toBe(
      "true",
    );
    await fireEvent.press(screen.getByRole("button", { name: "Geçmiş ve istatistiği göster" }));
    expect(await screen.findByTestId("session-widgets")).toBeTruthy();
  });

  it("folds each widget under the session on phones", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/stats": () =>
        json(200, {
          from: "2026-11-20",
          to: "2026-11-26",
          days: [],
          items: [],
          work_ms: 0,
          break_ms: 0,
        }),
      "GET /sessions/stats/items": () => json(200, { scope: "week", items: [] }),
      "GET /sessions": () => json(200, []),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /sessions/shared": () => json(200, []),
    });
    await open(server);
    const history = await screen.findByRole("button", { name: "Geçmiş oturumlar" });
    expect(history).not.toBeExpanded();
    expect(screen.queryByText("Henüz oturum yok.")).toBeNull();
    await fireEvent.press(history);
    expect(await screen.findByText("Henüz oturum yok.")).toBeTruthy();
    expect(screen.queryByTestId("session-widgets")).toBeNull();
  });
});

describe("shared sessions (W6)", () => {
  const friends = [
    { user_id: "u2", display_name: "Ayşe", since: iso(T0) },
    { user_id: "u3", display_name: "Can", since: iso(T0) },
  ];
  const sharedSession = (extra: Partial<WorkSession> = {}) =>
    session(stopped, {
      id: "s2",
      shared: true,
      created_by: "u2",
      participants: ["u2", "u1"],
      ...extra,
    });

  it("lists my open sessions, personal and shared, and opens each on its own (W10)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () =>
        json(200, session({ ...stopped, state: "paused", mode: "stopwatch" })),
      "GET /friends": () => json(200, friends),
      "GET /sessions/shared": () => json(200, [sharedSession()]),
      "GET /sessions/invitations": () => json(200, []),
      "GET /sessions/s2": () => json(200, sharedSession()),
    });
    await open(server, "/session");
    expect(await screen.findByText("Kişisel oturum")).toBeTruthy();
    expect(screen.getByText("Kronometre · Duraklatıldı")).toBeTruthy();
    expect(await screen.findByText("Katılımcılar: Ayşe, Sen")).toBeTruthy();
    // No nested timer: the list only lists.
    expect(screen.queryByLabelText("Süre")).toBeNull();
    // A personal session is open, so there is none to start.
    expect(screen.queryByRole("button", { name: "Kişisel oturum başlat" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Ayşe, Sen ile oturumu aç" }));
    expect(await screen.findByText("Katılımcılar")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Oturumlara dön" }));
    await fireEvent.press(await screen.findByRole("button", { name: "Kişisel oturumu aç" }));
    expect(await screen.findByLabelText("Süre")).toBeTruthy();
  });

  it("starts a personal session from the list when none is open (W10)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /friends": () => json(200, []),
      "GET /sessions/shared": () => json(200, []),
      "GET /sessions/invitations": () => json(200, []),
    });
    await open(server, "/session");
    expect(
      await screen.findByText(
        "Açık oturumun yok. Kişisel bir oturum başlat ya da arkadaşlarınla aç.",
      ),
    ).toBeTruthy();
    expect(screen.getByText("Ortak oturum için önce arkadaş ekle.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Kişisel oturum başlat" }));
    expect(await screen.findByText("Yeni oturum")).toBeTruthy();
  });

  it("names participants and offers only friends who are not in yet", () => {
    const labels = { you: "Sen", someone: "Katılımcı" };
    expect(participantName("u1", "u1", friends, labels)).toBe("Sen");
    expect(participantName("u2", "u1", friends, labels)).toBe("Ayşe");
    expect(participantName("x", "u1", friends, labels)).toBe("Katılımcı");
    expect(invitable(friends, ["u1", "u2"]).map((f) => f.user_id)).toEqual(["u3"]);
  });

  it("joins a friend's session from an invitation", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /friends": () => json(200, friends),
      "GET /sessions/shared": () => json(200, []),
      "GET /sessions/invitations": () =>
        json(200, [{ session_id: "s2", invited_by: "u2", created_at: iso(T0) }]),
      "POST /sessions/s2/join": () => json(200, sharedSession()),
      "GET /sessions/s2": () => json(200, sharedSession()),
    });
    await open(server, "/session");
    expect(await screen.findByText("Ayşe seni ortak oturuma çağırıyor.")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Ayşe kişisinin oturumuna katıl" }));
    expect(await screen.findByText("Katılımcılar")).toBeTruthy();
    expect(screen.getByText("Sen")).toBeTruthy();
    expect(server.calls.find((c) => c.path === "/sessions/s2/join")?.body).toEqual({});
  });

  it("invites a friend and leaves a session someone else opened", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /friends": () => json(200, friends),
      "GET /sessions/s2": () => json(200, sharedSession()),
      "POST /sessions/s2/invitations": () => json(204),
      "POST /sessions/s2/leave": () => json(204),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /sessions/shared": () => json(200, []),
      "GET /sessions/invitations": () => json(200, []),
    });
    await renderApp(server.api, "/session?shared=s2", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByText("Ayşe")).toBeTruthy();
    // Ayşe is already in; only Can can be invited.
    expect(screen.queryByRole("checkbox", { name: "Ayşe" })).toBeNull();
    await fireEvent.press(screen.getByRole("checkbox", { name: "Can" }));
    await fireEvent.press(screen.getByRole("button", { name: "Çağır (1)" }));
    await waitFor(() => {
      expect(server.calls.find((c) => c.path === "/sessions/s2/invitations")?.body).toEqual({
        user_id: "u3",
      });
    });
    expect(await screen.findByText("Davet gönderildi.")).toBeTruthy();
    // Not the one who opened it: leaving, not closing for everyone.
    expect(screen.queryByRole("button", { name: "Herkes için kapat" })).toBeNull();
    await fireEvent.press(screen.getByRole("button", { name: "Oturumdan ayrıl" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/sessions/s2/leave")).toBe(true);
    });
    expect(server.calls.some((c) => c.path === "/sessions/s2/close")).toBe(false);
  });

  it("tells the others the session closed and takes them back to sessions (W10)", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /friends": () => json(200, friends),
      "GET /sessions/s2": () => json(200, sharedSession({ open: false })),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /sessions/shared": () => json(200, []),
      "GET /sessions/invitations": () => json(200, []),
    });
    await renderApp(server.api, "/session?shared=s2", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByText("Oturum kapandı")).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Oturumlara dön" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/sessions/current")).toBe(true);
    });
    expect(screen.queryByText("Oturum kapandı")).toBeNull();
  });

  it("lets the one who opened it close it for everyone", async () => {
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /friends": () => json(200, friends),
      "GET /sessions/s2": () => json(200, sharedSession({ created_by: "u1" })),
      "POST /sessions/s2/close": () => json(200, sharedSession({ created_by: "u1", open: false })),
      "GET /sessions/current": () => json(404, { error: { code: "not_found", message: "x" } }),
      "GET /sessions/shared": () => json(200, []),
      "GET /sessions/invitations": () => json(200, []),
    });
    await renderApp(server.api, "/session?shared=s2", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Herkes için kapat" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/sessions/s2/close")).toBe(true);
    });
  });
});
