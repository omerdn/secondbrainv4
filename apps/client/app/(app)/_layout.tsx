import { Slot } from "expo-router";
import { useState } from "react";

import { SessionGate, useSession, VerifyEmailBanner } from "@/features/auth";
import { CreateHost, type CreateKind, useNewShortcut } from "@/features/create";
import { DetailHost } from "@/features/detail";
import { useIncomingCount } from "@/features/friends";
import { DesktopTray } from "@/features/glance";
import { useUnreadCount } from "@/features/notifications";
import { SearchSheet, useSearchShortcut } from "@/features/search";
import { SettingsHost } from "@/features/settings";
import { AppShell } from "@/features/shell";
import { PinnedViews } from "@/features/views";
import { TagFilterProvider, TagStrip } from "@/lib/tag-filter";

/** Every signed-in screen: session gate (T0.4.5) + app shell (T0.4.6) + global search (T2.7.6) + menu bar glance (T7.3.2) + "Yeni ekle" (T7.8.5). */
export default function AppLayout() {
  return (
    <SessionGate require="signedIn">
      <Shell />
    </SessionGate>
  );
}

function Shell() {
  const { state, signOut } = useSession();
  const [searching, setSearching] = useState(false);
  const openSearch = () => {
    setSearching(true);
  };
  useSearchShortcut(openSearch);
  const [creating, setCreating] = useState<CreateKind | null>(null);
  // "N" opens the most common window, a new task (PRD H7); the button offers every kind.
  useNewShortcut(() => {
    setCreating("task");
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
        onCreate={setCreating}
        badges={{ notifications: unread, friends: requests }}
      >
        <VerifyEmailBanner />
        <Slot />
        <DetailHost />
        <CreateHost
          kind={creating}
          onClose={() => {
            setCreating(null);
          }}
        />
        <SettingsHost />
        <DesktopTray />
        <SearchSheet
          visible={searching}
          onClose={() => {
            setSearching(false);
          }}
        />
      </AppShell>
    </TagFilterProvider>
  );
}
