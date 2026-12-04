import { useBreakpoint } from "@secondbrain/ui";
import type { ReactNode } from "react";
import { View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { type NavBadges, NavBadgesContext } from "./badges";
import { Sidebar } from "./Sidebar";
import { TabBar } from "./TabBar";
import { TopBar } from "./TopBar";
import type { ShellAccount } from "./UserMenu";

/**
 * Frame of every signed-in screen (T0.4.6): from `md` on a sidebar of modules and a top bar
 * (T7.6.8), below it bottom tabs and a slim top row. The same component tree serves web, desktop
 * and mobile (ADR-0012); only the breakpoint decides.
 */
export function AppShell({
  account,
  onSignOut,
  sidebarExtra,
  topBar,
  onSearch,
  badges = {},
  children,
}: {
  account: ShellAccount | null;
  /** Called after the user confirms sign-out in the account menu. */
  onSignOut: () => void;
  /** Shown in the sidebar under the sections (pinned saved views). */
  sidebarExtra?: ReactNode;
  /** Under the top bar, above every screen: the tag strip (PRD E5); on wide screens it overlaps the bar's edge. */
  topBar?: ReactNode;
  /** Opens global search from the top bar. */
  onSearch?: () => void;
  /** Counts on navigation entries (unread notifications). */
  badges?: NavBadges;
  children: ReactNode;
}) {
  const compact = useBreakpoint() === "compact";
  const insets = useSafeAreaInsets();
  return (
    <NavBadgesContext.Provider value={badges}>
      <View className={compact ? "flex-1 bg-background" : "flex-1 flex-row bg-background"}>
        {compact ? null : <Sidebar extra={sidebarExtra} />}
        {/* The top inset sits here so anything above a screen (banners) clears the notch too. */}
        <View className="flex-1" style={{ paddingTop: insets.top }}>
          <TopBar compact={compact} account={account} onSearch={onSearch} onSignOut={onSignOut} />
          {/* Wide: the strip floats on the top bar's bottom edge (E5, T7.6.9) and draws itself. */}
          {topBar}
          {children}
        </View>
        {compact ? <TabBar /> : null}
      </View>
    </NavBadgesContext.Provider>
  );
}
