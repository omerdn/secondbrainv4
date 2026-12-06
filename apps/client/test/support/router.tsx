import { Slot } from "expo-router";
import { fireEvent, renderRouter, screen } from "expo-router/testing-library";
import type { ComponentType } from "react";

import { ToastProvider } from "@secondbrain/ui";

import type { TokenStore, Transport } from "@/features/auth/session";

import AppLayout from "../../app/(app)/_layout";
import Archive from "../../app/(app)/archive";
import Calendar from "../../app/(app)/calendar";
import Friends from "../../app/(app)/friends";
import TeamActivityRoute from "../../app/(app)/teams/[id]/activity";
import TeamDashboardRoute from "../../app/(app)/teams/[id]/dashboard";
import TeamDetailRoute from "../../app/(app)/teams/[id]/index";
import Teams from "../../app/(app)/teams/index";
import Goals from "../../app/(app)/goals";
import Today from "../../app/(app)/index";
import ItemDetail from "../../app/(app)/items/[id]";
import More from "../../app/(app)/more";
import Notebooks from "../../app/(app)/notebooks";
import Notifications from "../../app/(app)/notifications/index";
import NotificationPreferences from "../../app/(app)/notifications/preferences";
import PageDetail from "../../app/(app)/pages/[id]";
import Routines from "../../app/(app)/routines";
import Session from "../../app/(app)/session/index";
import SessionStats from "../../app/(app)/session/stats";
import Settings from "../../app/(app)/settings";
import Tags from "../../app/(app)/tags";
import Tasks from "../../app/(app)/tasks";
import TaskDetail from "../../app/(app)/tasks/[id]";
import GoalDetail from "../../app/(app)/goals/[id]";
import RoutineDetail from "../../app/(app)/routines/[id]";
import Trackers from "../../app/(app)/trackers";
import TrackerDetail from "../../app/(app)/trackers/[id]";
import Trash from "../../app/(app)/trash";
import Views from "../../app/(app)/views";
import AuthLayout from "../../app/(auth)/_layout";
import Consent from "../../app/(auth)/consent";
import ForgotPassword from "../../app/(auth)/forgot-password";
import Login from "../../app/(auth)/login";
import Register from "../../app/(auth)/register";
import Legal from "../../app/legal/[kind]";
import ResetPassword from "../../app/reset-password";
import VerifyEmail from "../../app/verify-email";
import { type fakeServer, memoryTokenStore, Providers } from "./api";

/** The real routes under the test providers. */
export function renderApp(
  api: ReturnType<typeof fakeServer>["api"],
  initialUrl: string,
  {
    transport = "bearer",
    tokenStore = memoryTokenStore(),
    devices,
    routes = {},
  }: {
    transport?: Transport;
    tokenStore?: TokenStore;
    devices?: () => string[];
    /** More routes, e.g. an add-on module's screen. */
    routes?: Record<string, ComponentType>;
  } = {},
) {
  function Root() {
    return (
      <Providers api={api} transport={transport} tokenStore={tokenStore} devices={devices}>
        <ToastProvider>
          <Slot />
        </ToastProvider>
      </Providers>
    );
  }
  return renderRouter(
    {
      _layout: Root,
      "(app)/_layout": AppLayout,
      "(app)/index": Today,
      "(app)/tasks": Tasks,
      "(app)/tasks/[id]": TaskDetail,
      "(app)/routines": Routines,
      "(app)/friends": Friends,
      "(app)/teams/index": Teams,
      "(app)/teams/[id]/index": TeamDetailRoute,
      "(app)/teams/[id]/dashboard": TeamDashboardRoute,
      "(app)/teams/[id]/activity": TeamActivityRoute,
      "(app)/goals": Goals,
      "(app)/goals/[id]": GoalDetail,
      "(app)/routines/[id]": RoutineDetail,
      "(app)/trackers": Trackers,
      "(app)/trackers/[id]": TrackerDetail,
      "(app)/notebooks": Notebooks,
      "(app)/notifications/index": Notifications,
      "(app)/notifications/preferences": NotificationPreferences,
      "(app)/pages/[id]": PageDetail,
      "(app)/calendar": Calendar,
      "(app)/tags": Tags,
      "(app)/views": Views,
      "(app)/archive": Archive,
      "(app)/trash": Trash,
      "(app)/session/index": Session,
      "(app)/session/stats": SessionStats,
      "(app)/settings": Settings,
      "(app)/more": More,
      "(app)/items/[id]": ItemDetail,
      "(auth)/_layout": AuthLayout,
      "(auth)/login": Login,
      "(auth)/register": Register,
      "(auth)/forgot-password": ForgotPassword,
      "(auth)/consent": Consent,
      "legal/[kind]": Legal,
      "reset-password": ResetPassword,
      "verify-email": VerifyEmail,
      ...routes,
    },
    { initialUrl },
  );
}

/**
 * Walks a step-by-step creation (UX11) forward to its summary: optional steps are skipped, the
 * rest go on with "İleri". The current step must already be filled in.
 */
export async function toSummary(finish = "Oluştur") {
  for (let step = 0; step < 8; step += 1) {
    if (screen.queryByRole("button", { name: finish }) !== null) return;
    const skip = screen.queryByRole("button", { name: "Atla" });
    await fireEvent.press(skip ?? screen.getByRole("button", { name: "İleri" }));
  }
  throw new Error("the summary was not reached");
}
