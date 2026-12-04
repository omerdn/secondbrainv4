import { ApiProvider } from "@secondbrain/api-client/react";
import type { Notification, NotificationPreference } from "@secondbrain/api-types";
import { QueryClient } from "@tanstack/react-query";
import { Slot } from "expo-router";
import { act, fireEvent, renderRouter, screen, waitFor } from "expo-router/testing-library";
import { Text } from "react-native";

import { ConnectivityProvider } from "@/connectivity";
import { APP_NAME } from "@/lib/app-info";
import { DesktopNotifications, DesktopNotificationsCard } from "@/features/notifications";
import type {
  DesktopNotice,
  DesktopNotifier,
  DesktopPermission,
} from "@/lib/desktop-notifications";

import { fakeServer, json } from "./support/api";
import { fakeLinks, fakeNetwork } from "./support/connectivity";

const reaction: Notification = {
  id: "n1",
  payload: {
    type: "reaction",
    activity_id: "a1",
    item_id: "t1",
    item_kind: "task",
    item_title: "Koşu",
    activity_kind: "completed",
    emoji: "👏",
    from_user: "u2",
    from_name: "Ada",
  },
  read_at: null,
  created_at: "2026-12-04T09:00:00Z",
};

function fakeNotifier(permission: DesktopPermission, inFront = false) {
  const shown: DesktopNotice[] = [];
  let open: ((path: string) => void) | null = null;
  const state = { permission, requests: 0 };
  const notifier: DesktopNotifier = {
    permission: () => Promise.resolve(state.permission),
    requestPermission: () => {
      state.requests += 1;
      state.permission = "granted";
      return Promise.resolve(state.permission);
    },
    show: (notice) => shown.push(notice),
    inFront: () => inFront,
    onOpen: (onOpen) => {
      open = onOpen;
      return () => {
        open = null;
      };
    },
  };
  return { notifier, shown, state, click: (path: string) => open?.(path) };
}

async function setup(notifier: DesktopNotifier, channels: NotificationPreference["channels"]) {
  const server = fakeServer({
    "GET /notifications": () => json(200, { notifications: [reaction], unread: 1 }),
    "GET /notifications/preferences": () =>
      json(200, [{ kind: "reaction", channels, default: false }]),
  });
  const links = fakeLinks();
  const network = fakeNetwork();
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  function Root() {
    return (
      <ApiProvider api={server.api} queryClient={queryClient} idempotencyKey={() => "key"}>
        <ConnectivityProvider
          userId="u1"
          openLink={links.open}
          network={network.source}
          random={() => 0}
        >
          <DesktopNotifications notifier={notifier} />
          <Slot />
        </ConnectivityProvider>
      </ApiProvider>
    );
  }
  await renderRouter(
    {
      _layout: Root,
      index: () => <Text>home</Text>,
      tasks: () => <Text>task screen</Text>,
    },
    { initialUrl: "/" },
  );
  await screen.findByText("home");
  const announce = () =>
    act(() => {
      links.last().handlers.up();
      links.last().handlers.message?.({
        type: "event",
        channel: "user:u1",
        event: { name: "notification.new", data: { id: "n1" } },
      });
    });
  return { server, announce };
}

// T4.1.2: new notifications become OS notifications on the desktop.
describe("DesktopNotifications", () => {
  it("shows the notification of a push type and opens its screen on click (BL1, BL3)", async () => {
    const fake = fakeNotifier("granted");
    const { announce } = await setup(fake.notifier, ["in_app", "push"]);
    await announce();
    await waitFor(() => {
      expect(fake.shown).toHaveLength(1);
    });
    expect(fake.shown[0]).toEqual({
      title: APP_NAME,
      body: expect.stringContaining("Koşu") as string,
      path: "/tasks?detail=task%3At1",
    });
    await act(() => {
      fake.click("/tasks?detail=task%3At1");
      return Promise.resolve();
    });
    expect(screen).toHavePathname("/tasks");
    expect(screen).toHaveSearchParams({ detail: "task:t1" });
  });

  it("respects a type without the push channel (BL3)", async () => {
    const fake = fakeNotifier("granted");
    const { announce, server } = await setup(fake.notifier, ["in_app"]);
    await announce();
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/notifications/preferences")).toBe(true);
    });
    await act(() => Promise.resolve());
    expect(fake.shown).toHaveLength(0);
  });

  it("stays quiet while the window is in front: the center shows it", async () => {
    const fake = fakeNotifier("granted", true);
    const { announce, server } = await setup(fake.notifier, ["in_app", "push"]);
    await announce();
    await act(() => Promise.resolve());
    expect(fake.shown).toHaveLength(0);
    expect(server.calls.some((c) => c.path === "/notifications/preferences")).toBe(false);
  });

  it("asks for permission once when it was never given", async () => {
    const fake = fakeNotifier("default");
    const { announce } = await setup(fake.notifier, ["push"]);
    await announce();
    await waitFor(() => {
      expect(fake.shown).toHaveLength(1);
    });
    expect(fake.state.requests).toBe(1);
  });

  it("shows nothing when the OS denied notifications", async () => {
    const fake = fakeNotifier("denied");
    const { announce, server } = await setup(fake.notifier, ["push"]);
    await announce();
    await waitFor(() => {
      expect(server.calls.some((c) => c.path === "/notifications/preferences")).toBe(true);
    });
    await act(() => Promise.resolve());
    expect(fake.shown).toHaveLength(0);
    expect(fake.state.requests).toBe(0);
  });
});

describe("DesktopNotificationsCard", () => {
  async function card(notifier: DesktopNotifier | null) {
    const server = fakeServer({});
    const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    await renderRouter(
      {
        index: () => (
          <ApiProvider api={server.api} queryClient={queryClient} idempotencyKey={() => "key"}>
            <Text>preferences</Text>
            <DesktopNotificationsCard notifier={notifier} />
          </ApiProvider>
        ),
      },
      { initialUrl: "/" },
    );
    await screen.findByText("preferences");
  }

  it("asks the OS for permission", async () => {
    const fake = fakeNotifier("default");
    await card(fake.notifier);
    const allow = await screen.findByRole("button", { name: "İzin ver" });
    await fireEvent.press(allow);
    expect(fake.state.requests).toBe(1);
    expect(await screen.findByText(/^Açık\./)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "İzin ver" })).toBeNull();
  });

  it("is hidden outside the desktop shell", async () => {
    await card(null);
    expect(screen.queryByText("Masaüstü bildirimleri")).toBeNull();
  });
});
