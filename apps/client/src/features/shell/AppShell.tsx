import { Drawer, themes, useBreakpoint, useMenu, useScheme } from "@secondbrain/ui";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import type { CreateKind } from "@/features/create";

import { type NavBadges, NavBadgesContext } from "./badges";
import { NewMenu } from "./NewButton";
import { Sidebar, SidebarContent } from "./Sidebar";
import { TabBar } from "./TabBar";
import { TopBar } from "./TopBar";
import type { ShellAccount } from "./UserMenu";

/**
 * Frame of every signed-in screen (T0.4.6, design: Sidebar and Topbar). From `md` on a grouped
 * sidebar and a top bar; below it bottom tabs with the round "+" and a slim top row, the
 * sidebar becoming a drawer behind "Daha fazla" (PRD UX6). The same component tree serves web,
 * desktop and mobile (ADR-0012); only the breakpoint decides.
 */
export function AppShell({
  account,
  onSignOut,
  sidebarExtra,
  topBar,
  onSearch,
  onCreate,
  badges = {},
  children,
}: {
  account: ShellAccount | null;
  /** Called after the user confirms sign-out in the account menu. */
  onSignOut: () => void;
  /** Shown in the sidebar under Düzen (pinned saved views). */
  sidebarExtra?: ReactNode;
  /** Under the top bar, above every screen: the tag strip (PRD E5); on wide screens it overlaps the bar's edge. */
  topBar?: ReactNode;
  /** Opens global search from the top bar. */
  onSearch?: () => void;
  /** "Yeni ekle": opens the creation window of a kind. */
  onCreate?: (kind: CreateKind) => void;
  /** Counts on navigation entries (unread notifications, friend requests). */
  badges?: NavBadges;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const compact = useBreakpoint() === "compact";
  const scheme = useScheme();
  const insets = useSafeAreaInsets();
  const [drawerOpen, setDrawerOpen] = useState(false);
  const newMenu = useMenu();
  const closeDrawer = () => setDrawerOpen(false);
  return (
    <NavBadgesContext.Provider value={badges}>
      <View className={compact ? "flex-1 bg-background" : "flex-1 flex-row bg-background"}>
        {compact ? null : (
          <Sidebar extra={sidebarExtra} {...(onCreate === undefined ? {} : { onCreate })} />
        )}
        {/* The top inset sits here so anything above a screen (banners) clears the notch too. */}
        <View className="flex-1" style={{ paddingTop: insets.top }}>
          <TopBar compact={compact} account={account} onSearch={onSearch} onSignOut={onSignOut} />
          {/* Wide: the strip floats on the top bar's bottom edge (E5, T7.6.9) and draws itself. */}
          {topBar}
          {children}
        </View>
        {compact ? (
          <View ref={newMenu.anchorRef} collapsable={false}>
            <TabBar
              {...(onCreate === undefined ? {} : { onNew: newMenu.show })}
              onMore={() => setDrawerOpen(true)}
              moreOpen={drawerOpen}
            />
          </View>
        ) : null}
      </View>
      {compact ? (
        <>
          <Drawer
            visible={drawerOpen}
            onClose={closeDrawer}
            title={t("shell.menu")}
            closeLabel={t("shell.cancel")}
            side="left"
            width={304}
            bare
          >
            <View
              testID="nav-drawer"
              style={{
                flex: 1,
                paddingTop: insets.top,
                paddingBottom: insets.bottom,
                backgroundColor: themes[scheme]["surface-2"],
              }}
            >
              <SidebarContent
                extra={sidebarExtra}
                onNavigate={closeDrawer}
                {...(onCreate === undefined
                  ? {}
                  : {
                      onCreate: (kind: CreateKind) => {
                        closeDrawer();
                        onCreate(kind);
                      },
                    })}
              />
            </View>
          </Drawer>
          {onCreate === undefined ? null : (
            <NewMenu
              visible={newMenu.open}
              onClose={newMenu.hide}
              anchorRef={newMenu.anchorRef}
              onCreate={onCreate}
            />
          )}
        </>
      ) : null}
    </NavBadgesContext.Provider>
  );
}
