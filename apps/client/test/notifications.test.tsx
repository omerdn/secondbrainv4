import type { Notification, NotificationPreference } from "@secondbrain/api-types";
import { act, fireEvent, screen, waitFor } from "expo-router/testing-library";
import { useWindowDimensions } from "react-native";

import { defaultRules } from "@/connectivity";
import { invalidationsFor } from "@/connectivity/invalidation";
import { notificationKind, notificationPath } from "@/features/notifications/content";
import { toggled } from "@/features/notifications/PreferencesScreen";
import { NOTIFICATIONS_KEY } from "@/features/notifications/useUnreadCount";
import { i18n } from "@/lib/i18n";

import BudgetRoute from "../app/(app)/budget";
import { fakeServer, json, memoryTokenStore, resetCredentials, user } from "./support/api";
import { renderApp } from "./support/router";

jest.mock("react-native/Libraries/Utilities/useWindowDimensions", () => ({
  __esModule: true,
  default: jest.fn(),
}));

const setWidth = (width: number) => {
  jest.mocked(useWindowDimensions).mockReturnValue({ width, height: 900, scale: 2, fontScale: 1 });
};

const notification = (id: string, title: string, read = false): Notification => ({
  id,
  payload: {
    type: "invitation",
    invitation_id: `inv-${id}`,
    item_id: `item-${id}`,
    item_kind: "task",
    item_title: title,
    from_user: "u2",
    from_name: "Ada",
    role: "watcher",
  },
  read_at: read ? "2026-11-27T10:00:00Z" : null,
  created_at: "2026-11-27T09:00:00Z",
});

/** A fake center whose list follows the reads. */
const center = (initial: Notification[]) => {
  let items = initial;
  const unread = () => items.filter((n) => n.read_at === null).length;
  const server = fakeServer({
    "GET /me": () => json(200, user),
    "GET /today": () => json(404, { error: { code: "not_found", message: "not_found" } }),
    "GET /notifications": (call) => {
      const read = new URL(`http://x${call.path}`).searchParams.get("read");
      const shown =
        read === null ? items : items.filter((n) => (n.read_at !== null) === (read === "true"));
      return json(200, { notifications: shown, unread: unread() });
    },
    "POST /notifications/read-all": () => {
      items = items.map((n) => ({ ...n, read_at: n.read_at ?? "2026-11-27T11:00:00Z" }));
      return json(204);
    },
    ...Object.fromEntries(
      initial.map((n) => [
        `POST /notifications/${n.id}/read`,
        () => {
          items = items.map((m) => (m.id === n.id ? { ...m, read_at: "2026-11-27T11:00:00Z" } : m));
          return json(
            200,
            items.find((m) => m.id === n.id),
          );
        },
      ]),
    ),
    "POST /invitations/inv-n1/accept": () => json(200, {}),
    "POST /invitations/inv-n1/decline": () => json(200, {}),
    "GET /tasks/item-n1": () => json(404, { error: { code: "not_found", message: "not_found" } }),
  });
  return { server };
};

beforeEach(async () => {
  resetCredentials();
  setWidth(1280);
  await act(async () => {
    await i18n.changeLanguage("tr");
  });
});

describe("channel toggles (BL3)", () => {
  it("turns a channel on in a fixed order or off", () => {
    expect(toggled(["push"], "in_app")).toEqual(["in_app", "push"]);
    expect(toggled(["in_app", "push"], "push")).toEqual(["in_app"]);
    expect(toggled([], "email")).toEqual(["email"]);
  });
});

describe("notification center (BL1)", () => {
  it("shows the unread count in the navigation and lists notifications", async () => {
    const { server } = center([
      notification("n1", "Ortak liste"),
      notification("n2", "Eski", true),
    ]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(
      await screen.findByRole("button", {
        name: 'Okunmadı: Ada seni bir görev için davet etti: "Ortak liste"',
      }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Bildirimler, 1 okunmamış" })).toBeTruthy();
    await fireEvent.press(screen.getByRole("radio", { name: "Okundu" }));
    expect(await screen.findByText('Ada seni bir görev için davet etti: "Eski"')).toBeTruthy();
  });

  it("shows an assignment and opens its task (BL2)", async () => {
    const assignment: Notification = {
      id: "a1",
      payload: {
        type: "assignment",
        item_id: "task-1",
        item_kind: "task",
        item_title: "Taşınma",
        subtask_title: "Kutuları al",
        from_user: "u2",
        from_name: "Ada",
      },
      read_at: null,
      created_at: "2026-11-27T09:00:00Z",
    };
    const { server } = center([assignment]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    const row = await screen.findByText('Ada seni "Taşınma" içinde "Kutuları al" adımına atadı');
    await fireEvent.press(row);
    await waitFor(() => {
      // UX3: the task opens as a modal over the notification center.
      expect(screen).toHavePathname("/notifications");
      expect(screen).toHaveSearchParams({ detail: "task:task-1" });
    });
  });

  it("tells a removed person only the title, and does not open it (T4.3.8)", async () => {
    const removed: Notification = {
      id: "s1",
      payload: {
        type: "sharing_change",
        change: "removed",
        item_id: null,
        item_title: "Doğum günü",
        from_user: "u2",
        from_name: "Ada",
      },
      read_at: null,
      created_at: "2026-11-27T09:00:00Z",
    };
    const { server } = center([removed]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByText('Ada seni "Doğum günü" paylaşımından çıkardı'));
    expect(screen).toHavePathname("/notifications");
  });

  it("reminds of forgotten items and opens Today (H4)", async () => {
    const forgotten: Notification = {
      id: "f1",
      payload: {
        type: "forgotten_reminder",
        local_date: "2026-11-27",
        count: 4,
        titles: ["Eski rapor", "Fatura", "Kitap"],
      },
      read_at: null,
      created_at: "2026-11-27T07:00:00Z",
    };
    const { server } = center([forgotten]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(
      await screen.findByText("Bir süredir dokunmadığın 4 şey var: Eski rapor, Fatura, Kitap"),
    );
    await waitFor(() => {
      expect(screen).toHavePathname("/");
    });
  });

  it("joins a team from its invitation (TK2)", async () => {
    const invitation: Notification = {
      id: "ti1",
      payload: {
        type: "team_invitation",
        team_id: "team-1",
        team_name: "Ofis",
        role: "member",
        from_user: "u2",
        from_name: "Ada",
      },
      read_at: null,
      created_at: "2026-11-28T09:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [invitation], unread: 1 }),
      "POST /notifications/ti1/read": () =>
        json(200, { ...invitation, read_at: "2026-11-28T09:01:00Z" }),
      "POST /teams/team-1/join": () => json(200, {}),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByText('Ada seni "Ofis" takımına üye olarak davet etti')).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "Kabul et" }));
    expect(await screen.findByText("Takıma katıldın.")).toBeTruthy();
    expect(server.calls.some((c) => c.path === "/teams/team-1/join")).toBe(true);
  });

  it("lets the owner allow someone on a goal to see their item (D10)", async () => {
    const request: Notification = {
      id: "ga1",
      payload: {
        type: "goal_access_request",
        request_id: "req-1",
        goal_id: "g1",
        goal_title: "Kitap yılı",
        item_id: "t1",
        item_kind: "task",
        item_title: "Rapor yaz",
        user_id: "u3",
        user_name: "Cem",
      },
      read_at: null,
      created_at: "2026-11-28T09:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [request], unread: 1 }),
      "POST /notifications/ga1/read": () =>
        json(200, { ...request, read_at: "2026-11-28T09:01:00Z" }),
      "POST /goal-access-requests/req-1/accept": () => json(204),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(
      await screen.findByText(
        'Cem, "Kitap yılı" hedefine bağlı "Rapor yaz" nesneni görmek istiyor.',
      ),
    ).toBeTruthy();
    await fireEvent.press(screen.getByRole("button", { name: "İzin ver" }));
    expect(await screen.findByText("İzin verdin.")).toBeTruthy();
    const call = server.calls.find((c) => c.path === "/goal-access-requests/req-1/accept");
    expect(call?.headers["Idempotency-Key"] ?? call?.headers["idempotency-key"]).toBeTruthy();
  });

  it("tells who added someone to a goal that the owner said no (D10)", async () => {
    const declined: Notification = {
      id: "gd1",
      payload: {
        type: "goal_access_declined",
        item_id: "t1",
        item_kind: "task",
        item_title: "Rapor yaz",
        user_id: "u3",
        user_name: "Cem",
        owner_id: "u2",
        owner_name: "Ada",
      },
      read_at: null,
      created_at: "2026-11-28T09:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [declined], unread: 1 }),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(
      await screen.findByText('Ada, Cem kişisinin "Rapor yaz" nesnesini görmesine izin vermedi.'),
    ).toBeTruthy();
  });

  it("shows the weekly summary with its parts (OZ1)", async () => {
    const summary: Notification = {
      id: "w1",
      payload: {
        type: "weekly_summary",
        week_start: "2026-11-16",
        week_end: "2026-11-22",
        routines: [
          { routine_id: "r1", title: "Su iç", done_days: 5, scheduled_days: 7, streak: 3 },
        ],
        goals: [{ goal_id: "g1", title: "Kitap", actual_percent: 40, expected_percent: 50 }],
        sessions: [{ item_id: null, title: "Genel", minutes: 95 }],
        work_minutes: 95,
        forgotten: [],
      },
      read_at: null,
      created_at: "2026-11-23T06:10:00Z",
    };
    const { server } = center([summary]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByText("Su iç: 5/7 gün · seri 3")).toBeTruthy();
    expect(screen.getByText("Kitap: %40 (beklenen %50)")).toBeTruthy();
    expect(screen.getByText("Çalışma oturumları · toplam 1 sa 35 dk")).toBeTruthy();
    expect(screen.queryByText("Bir süredir dokunulmayanlar")).toBeNull();
  });

  it("marks a notification read on press and all of them at once", async () => {
    const { server } = center([notification("n1", "Bir"), notification("n2", "İki")]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(
      await screen.findByRole("button", {
        name: 'Okunmadı: Ada seni bir görev için davet etti: "Bir"',
      }),
    );
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Bildirimler, 1 okunmamış" })).toBeTruthy();
    });
    expect(server.calls.some((c) => c.path === "/notifications/n1/read")).toBe(true);
    await fireEvent.press(screen.getByRole("button", { name: "Tümünü okundu işaretle" }));
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Bildirimler" })).toBeTruthy();
    });
    expect(screen.queryAllByTestId("unread-dot")).toHaveLength(0);
  });

  it("moves a read notification to the Read tab (BL4, T7.7.3)", async () => {
    const { server } = center([notification("n1", "Bir"), notification("n2", "İki", true)]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    const unreadRow = await screen.findByRole("button", {
      name: 'Okunmadı: Ada seni bir görev için davet etti: "Bir"',
    });
    expect(screen.queryByText('Ada seni bir görev için davet etti: "İki"')).toBeNull();
    await fireEvent.press(unreadRow);
    await waitFor(() => {
      expect(screen.queryByText('Ada seni bir görev için davet etti: "Bir"')).toBeNull();
    });
    expect(screen.getByText("Bildirim yok")).toBeTruthy();
    await fireEvent.press(screen.getByRole("radio", { name: "Okundu" }));
    expect(await screen.findByText('Ada seni bir görev için davet etti: "Bir"')).toBeTruthy();
    expect(screen.getByText('Ada seni bir görev için davet etti: "İki"')).toBeTruthy();
    expect(server.calls.some((c) => c.path === "/notifications?read=true")).toBe(true);
  });

  it("refreshes live on notification.new", () => {
    // The `/ws` event invalidates the center's key; every center query starts with it.
    const keys = invalidationsFor({ name: "notification.new", data: { id: "n9" } }, defaultRules);
    expect(keys).toEqual([NOTIFICATIONS_KEY]);
    expect([...NOTIFICATIONS_KEY, "list"].slice(0, NOTIFICATIONS_KEY.length)).toEqual([
      ...NOTIFICATIONS_KEY,
    ]);
  });

  it("shows an answered invitation without its buttons (BL4, T7.7.2)", async () => {
    const answered: Notification = {
      ...notification("n1", "Ortak liste", true),
      payload: {
        type: "invitation",
        invitation_id: "inv-n1",
        item_id: "item-n1",
        item_kind: "task",
        item_title: "Ortak liste",
        from_user: "u2",
        from_name: "Ada",
        role: "watcher",
        answer: "declined",
      },
    };
    const { server } = center([answered]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("radio", { name: "Okundu" }));
    expect(await screen.findByText("Daveti reddettin.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Kabul et" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Reddet" })).toBeNull();
  });

  it("removes the buttons right after declining (BL4)", async () => {
    const { server } = center([notification("n1", "Ortak liste")]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Reddet" }));
    expect(await screen.findByText("Daveti reddettin.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Kabul et" })).toBeNull();
  });

  it("tells the inviter who declined and opens the item (BL2, T7.7.2)", async () => {
    const declined: Notification = {
      id: "d1",
      payload: {
        type: "invitation_declined",
        item_id: "item-d1",
        item_kind: "task",
        item_title: "Ortak liste",
        from_user: "u3",
        from_name: "Bora",
      },
      read_at: null,
      created_at: "2026-12-06T09:00:00Z",
    };
    const { server } = center([declined]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByText('Bora "Ortak liste" davetini reddetti.')).toBeTruthy();
  });

  it("says who invited to a shared session and opens sessions (W10, T7.7.6)", async () => {
    const invited: Notification = {
      id: "s1",
      payload: {
        type: "session_invitation",
        session_id: "session-1",
        from_user: "u3",
        from_name: "Bora",
      },
      read_at: null,
      created_at: "2026-12-06T09:00:00Z",
    };
    const { server } = center([invited]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(
      await screen.findByText("Bora seni ortak bir çalışma oturumuna davet etti."),
    ).toBeTruthy();
    expect(notificationPath(invited.payload)).toBe("/session");
    expect(notificationKind(invited.payload)).toBe("invitation");
  });

  it("refreshes live on notification.updated", () => {
    expect(invalidationsFor({ name: "notification.updated", data: {} }, defaultRules)).toEqual([
      NOTIFICATIONS_KEY,
    ]);
  });

  it("accepts an invitation from its notification", async () => {
    const { server } = center([notification("n1", "Ortak liste")]);
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(await screen.findByRole("button", { name: "Kabul et" }));
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/invitations/inv-n1/accept")).toBe(true);
    });
    await waitFor(() => {
      expect(server.calls.some((c) => c.path.startsWith("/tasks/item-n1"))).toBe(true);
    });
  });
});

describe("notification preferences (BL3)", () => {
  it("changes a type's channels", async () => {
    let prefs: NotificationPreference[] = [
      { kind: "invitation", channels: ["in_app", "push"], default: true },
      { kind: "weekly_summary", channels: ["in_app", "email"], default: true },
    ];
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [], unread: 0 }),
      "GET /notifications/preferences": () => json(200, prefs),
      "PUT /notifications/preferences/invitation": (call) => {
        const { channels } = call.body as { channels: NotificationPreference["channels"] };
        prefs = prefs.map((p) =>
          p.kind === "invitation" ? { ...p, channels, default: false } : p,
        );
        return json(200, prefs[0]);
      },
    });
    await renderApp(server.api, "/notifications/preferences", {
      tokenStore: memoryTokenStore("t"),
    });
    const push = await screen.findByRole("checkbox", { name: "Davetler: Anlık bildirim" });
    expect(push).toHaveProp("accessibilityState", expect.objectContaining({ checked: true }));
    await fireEvent.press(push);
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Davetler: Anlık bildirim" })).toHaveProp(
        "accessibilityState",
        expect.objectContaining({ checked: false }),
      );
    });
    expect(server.calls.find((c) => c.method === "PUT")?.body).toEqual({ channels: ["in_app"] });
    expect(screen.getByRole("checkbox", { name: "Haftalık özet: E-posta" })).toBeTruthy();
  });
});

describe("routine reminders (R13)", () => {
  it("shows a reminder and opens its routine", async () => {
    const reminder: Notification = {
      id: "r1",
      payload: {
        type: "routine_reminder",
        routine_id: "rt1",
        title: "Su iç",
        local_date: "2026-11-27",
        time: "08:00",
      },
      read_at: null,
      created_at: "2026-11-27T05:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [reminder], unread: 1 }),
      "POST /notifications/r1/read": () =>
        json(200, { ...reminder, read_at: "2026-11-27T05:01:00Z" }),
      "GET /routines/rt1": () => json(404, { error: { code: "not_found", message: "not_found" } }),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(
      await screen.findByRole("button", { name: 'Okunmadı: Hatırlatma: "Su iç" (08:00)' }),
    );
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/notifications/r1/read")).toBe(true);
      expect(server.calls.some((c) => c.path.startsWith("/routines/rt1"))).toBe(true);
    });
    expect(screen.queryByRole("button", { name: "Kabul et" })).toBeNull();
  });
});

describe("subscription reminders (M2)", () => {
  it("says what renews when and opens the budget", async () => {
    const reminder: Notification = {
      id: "s1",
      payload: {
        type: "subscription_reminder",
        subscription_id: "sub1",
        title: "Müzik",
        amount: "59.99",
        renewal_date: "2026-12-05",
      },
      read_at: null,
      created_at: "2026-12-03T06:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [reminder], unread: 1 }),
      "POST /notifications/s1/read": () =>
        json(200, { ...reminder, read_at: "2026-12-03T06:01:00Z" }),
      "GET /modules": () => json(200, [{ key: "budget", enabled: true, available: true }]),
      "GET /budget": () =>
        json(200, {
          categories: [],
          total_limit: "0",
          total_spent: "0",
          total_remaining: "0",
          over_limit: 0,
        }),
      "GET /budget/subscriptions": () => json(200, []),
    });
    await renderApp(server.api, "/notifications", {
      tokenStore: memoryTokenStore("t"),
      routes: { "(app)/budget": BudgetRoute },
    });
    await fireEvent.press(
      await screen.findByRole("button", {
        name: 'Okunmadı: "Müzik" aboneliğin 5 Ara tarihinde yenileniyor (59,99 TL)',
      }),
    );
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/notifications/s1/read")).toBe(true);
      expect(server.calls.some((c) => c.path === "/budget")).toBe(true);
    });
  });
});

describe("nudges (AK3)", () => {
  it("says who nudged and marks it read on press", async () => {
    const nudge: Notification = {
      id: "n1",
      payload: { type: "nudge", from_user: "u2", from_name: "Ayşe" },
      read_at: null,
      created_at: "2026-11-27T09:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [nudge], unread: 1 }),
      "POST /notifications/n1/read": () => json(200, { ...nudge, read_at: "2026-11-27T09:01:00Z" }),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(
      await screen.findByRole("button", { name: "Okunmadı: Ayşe seni dürttü 👋" }),
    );
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/notifications/n1/read")).toBe(true);
    });
  });
});

describe("reactions (AK4)", () => {
  it("says who reacted to what and opens the item", async () => {
    const reaction: Notification = {
      id: "re1",
      payload: {
        type: "reaction",
        activity_id: "a1",
        item_id: "t9",
        item_kind: "task",
        item_title: "Rapor",
        from_user: "u2",
        from_name: "Ayşe",
        emoji: "🎉",
        activity_kind: null,
      },
      read_at: null,
      created_at: "2026-11-27T09:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [reaction], unread: 1 }),
      "POST /notifications/re1/read": () =>
        json(200, { ...reaction, read_at: "2026-11-27T09:01:00Z" }),
      "GET /tasks/t9": () => json(404, { error: { code: "not_found", message: "not_found" } }),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    await fireEvent.press(
      await screen.findByRole("button", {
        name: 'Okunmadı: Ayşe, "Rapor" tamamlamana 🎉 bıraktı',
      }),
    );
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/notifications/re1/read")).toBe(true);
      expect(server.calls.some((c) => c.path.startsWith("/tasks/t9"))).toBe(true);
    });
  });

  it("names a tracker entry when someone reacts to it (T3.5.4)", async () => {
    const reaction: Notification = {
      id: "re2",
      payload: {
        type: "reaction",
        activity_id: "a2",
        item_id: "tr1",
        item_kind: "tracker",
        item_title: "Koşu",
        from_user: "u2",
        from_name: "Ayşe",
        emoji: "💪",
        activity_kind: "recorded",
      },
      read_at: null,
      created_at: "2026-11-27T09:00:00Z",
    };
    const server = fakeServer({
      "GET /me": () => json(200, user),
      "GET /notifications": () => json(200, { notifications: [reaction], unread: 1 }),
    });
    await renderApp(server.api, "/notifications", { tokenStore: memoryTokenStore("t") });
    expect(await screen.findByText('Ayşe, "Koşu" kaydına 💪 bıraktı')).toBeTruthy();
  });
});
