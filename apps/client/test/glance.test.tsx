import { ApiProvider } from "@secondbrain/api-client/react";
import type { Item, RoutineDay, Today } from "@secondbrain/api-types";
import { QueryClient } from "@tanstack/react-query";
import { Slot } from "expo-router";
import { act, renderRouter, screen, waitFor } from "expo-router/testing-library";
import { Text } from "react-native";

import { DesktopTray, todayGlance, trayGlance } from "@/features/glance";
import { widgetTexts } from "@/features/glance/texts";
import type { DesktopTray as Tray, TrayGlance } from "@/lib/desktop-tray";
import { i18n } from "@/lib/i18n";

import { fakeServer, json } from "./support/api";

const at = "2026-12-04T09:00:00Z";
const date = "2026-12-04";
const t = i18n.t.bind(i18n);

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

const day = (scheduled: boolean, complete: boolean): RoutineDay => ({
  date,
  scheduled,
  target: 1,
  done: complete ? 1 : 0,
  complete,
});

const task = (id: string, title: string, due: string) => ({
  item: item(id, "task", title),
  due_date: due,
  done: 0,
  total: 1,
});

const sample = (): Today => ({
  today: date,
  routines: [
    { item: item("r1", "routine", "Su iç"), timezone: "Europe/Istanbul", day: day(true, true) },
    { item: item("r2", "routine", "Koşu"), timezone: "Europe/Istanbul", day: day(true, false) },
    { item: item("r3", "routine", "Yüzme"), timezone: "Europe/Istanbul", day: day(false, false) },
  ],
  overdue: [task("t1", "Rapor", "2026-12-01")],
  upcoming: [task("t2", "Fatura", date), task("t3", "Sunum", "2026-12-06")],
  goals: [],
  forgotten: [],
  forgotten_days: 7,
  resume: [],
  session: null,
});

describe("todayGlance (T7.3.2)", () => {
  it("lists overdue tasks first, then today's, and leaves later ones out", () => {
    const glance = todayGlance(sample());
    expect(glance.date).toBe(date);
    expect(glance.tasks).toEqual([
      { id: "t1", title: "Rapor", path: "/tasks?detail=task%3At1", overdue: true },
      { id: "t2", title: "Fatura", path: "/tasks?detail=task%3At2", overdue: false },
    ]);
    expect(glance.moreTasks).toBe(0);
  });

  it("counts only the routines scheduled today", () => {
    const glance = todayGlance(sample());
    expect(glance.routinesDone).toBe(1);
    expect(glance.routinesTotal).toBe(2);
  });

  it("cuts the list at the limit and counts the rest", () => {
    const glance = todayGlance(sample(), 1);
    expect(glance.tasks.map((x) => x.id)).toEqual(["t1"]);
    expect(glance.moreTasks).toBe(1);
  });
});

describe("widgetTexts", () => {
  beforeAll(() => i18n.changeLanguage("tr"));

  it("says the routine count and the overflow", () => {
    const texts = widgetTexts(todayGlance(sample(), 1), t);
    expect(texts.title).toBe("Bugün");
    expect(texts.routines).toBe("Rutinler: 1/2");
    expect(texts.more).toBe("+1 görev daha");
    expect(texts.signedOut).toBeNull();
  });

  it("asks to sign in when there is no glance", () => {
    const texts = widgetTexts(null, t);
    expect(texts.signedOut).toBe("Görmek için uygulamada giriş yap.");
    expect(texts.routines).toBe("");
    expect(texts.more).toBeNull();
  });
});

describe("trayGlance", () => {
  beforeAll(() => i18n.changeLanguage("tr"));

  it("puts the routine count in the title and the tasks in the menu", () => {
    const tray = trayGlance(todayGlance(sample(), 1), t);
    expect(tray.title).toBe("1/2");
    expect(tray.header).toBe("Bugün · Rutinler: 1/2");
    expect(tray.items).toEqual([
      { label: "! Rapor", path: "/tasks?detail=task%3At1" },
      { label: "+1 görev daha", path: "/" },
    ]);
    expect(tray.open_label).toBe("Routune'u aç");
    expect(tray.quit_label).toBe("Çık");
  });

  it("shows no title without routines and nothing while signed out", () => {
    const noRoutines = trayGlance(todayGlance({ ...sample(), routines: [] }), t);
    expect(noRoutines.title).toBeNull();
    const signedOut = trayGlance(null, t);
    expect(signedOut).toMatchObject({ title: null, header: null, items: [] });
  });
});

function fakeTray() {
  const sets: TrayGlance[] = [];
  let open: ((path: string) => void) | null = null;
  const tray: Tray = {
    set: (glance) => {
      sets.push(glance);
      return Promise.resolve();
    },
    onOpen: (onOpen) => {
      open = onOpen;
      return () => {
        open = null;
      };
    },
  };
  return { tray, sets, click: (path: string) => open?.(path), listening: () => open !== null };
}

describe("DesktopTray", () => {
  beforeAll(() => i18n.changeLanguage("tr"));

  it("mirrors Today in the menu bar and opens a clicked task", async () => {
    const server = fakeServer({ "GET /today": () => json(200, sample()) });
    const fake = fakeTray();
    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    function Root() {
      return (
        <ApiProvider api={server.api} queryClient={queryClient} idempotencyKey={() => "key"}>
          <DesktopTray tray={fake.tray} />
          <Slot />
        </ApiProvider>
      );
    }
    const view = await renderRouter(
      {
        _layout: Root,
        index: () => <Text>home</Text>,
        tasks: () => <Text>task screen</Text>,
      },
      { initialUrl: "/" },
    );
    await screen.findByText("home");
    await waitFor(() => {
      expect(fake.sets.at(-1)?.items.map((x) => x.label)).toEqual(["! Rapor", "Fatura"]);
    });
    expect(fake.sets.at(-1)?.title).toBe("1/2");

    await act(() => {
      fake.click("/tasks?detail=task%3At2");
      return Promise.resolve();
    });
    expect(screen).toHavePathname("/tasks");
    expect(screen).toHaveSearchParams({ detail: "task:t2" });

    await act(async () => {
      await view.unmount();
    });
    expect(fake.listening()).toBe(false);
    expect(fake.sets.at(-1)).toMatchObject({ title: null, items: [] });
  });

  it("does nothing outside the desktop shell", async () => {
    const server = fakeServer({ "GET /today": () => json(200, sample()) });
    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    await renderRouter(
      {
        index: () => (
          <ApiProvider api={server.api} queryClient={queryClient} idempotencyKey={() => "key"}>
            <DesktopTray tray={null} />
            <Text>home</Text>
          </ApiProvider>
        ),
      },
      { initialUrl: "/" },
    );
    await screen.findByText("home");
    expect(server.calls).toHaveLength(0);
  });
});
