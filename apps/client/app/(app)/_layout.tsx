import { Slot } from "expo-router";
import { useState } from "react";

import { SessionGate, useSession, VerifyEmailBanner } from "@/features/auth";
import { CreateProvider, useCreate } from "@/features/create";
import { DetailHost } from "@/features/detail";
import { useIncomingCount } from "@/features/friends";
import { DesktopTray } from "@/features/glance";
import { useUnreadCount } from "@/features/notifications";
import { CommandPalette, useCommands } from "@/features/search";
import { SettingsHost } from "@/features/settings";
import { AppShell } from "@/features/shell";
import { PinnedViews } from "@/features/views";
import { useCompleteTask } from "@/lib/complete-task";
import { focusedItem, useShortcuts, walkItems } from "@/lib/shortcuts";
import { TagFilterProvider, TagStrip } from "@/lib/tag-filter";

/** Every signed-in screen: session gate (T0.4.5) + app shell (T0.4.6) + command palette and shortcuts (T2.7.6, T7.8.16) + menu bar glance (T7.3.2) + "Yeni ekle" (T7.8.5). */
export default function AppLayout() {
  return (
    <SessionGate require="signedIn">
      <CreateProvider>
        <Shell />
      </CreateProvider>
    </SessionGate>
  );
}

function Shell() {
  const { state, signOut } = useSession();
  const [searching, setSearching] = useState(false);
  const openSearch = () => {
    setSearching(true);
  };
  const create = useCreate();
  const { commands, run } = useCommands();
  const completing = useCompleteTask();
  // N and R live with the creation windows (T7.8.16).
  useShortcuts({
    search: openSearch,
    session: () => {
      run("session");
    },
    theme: () => {
      run("theme");
    },
    next: () => {
      walkItems(1);
    },
    previous: () => {
      walkItems(-1);
    },
    complete: () => {
      const item = focusedItem();
      if (item?.kind === "task") completing.complete(item.id);
    },
  });
  const unread = useUnreadCount();
  const requests = useIncomingCount();
  // The gate above renders this only when signed in.
  const userId = state.status === "signedIn" ? state.user.id : "";
  return (
    <TagFilterProvider userId={userId}>
      <AppShell
        account={
          state.status === "signedIn"
            ? {
                name: state.user.display_name,
                email: state.user.email,
                avatarUrl: state.user.avatar_url,
              }
            : null
        }
        onSignOut={() => void signOut()}
        sidebarExtra={<PinnedViews />}
        topBar={<TagStrip />}
        onSearch={openSearch}
        onCreate={(kind) => {
          create.open(kind);
        }}
        badges={{ notifications: unread, friends: requests }}
      >
        <VerifyEmailBanner />
        <Slot />
        <DetailHost />
        <SettingsHost />
        <DesktopTray />
        <CommandPalette
          commands={commands}
          visible={searching}
          onClose={() => {
            setSearching(false);
          }}
        />
      </AppShell>
    </TagFilterProvider>
  );
}
