import { layout, Text } from "@secondbrain/ui";
import { usePathname } from "expo-router";
import type { ReactNode } from "react";
import { ScrollView, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { APP_NAME } from "@/lib/app-info";

import { useModuleDestinations } from "./moduleNav";
import { isActive, sidebarDestinations } from "./nav";
import { NavItem } from "./NavItem";

/**
 * Left navigation from the `md` breakpoint on (web, desktop, tablets). It holds the modules only:
 * search, calendar, friends, notifications, settings and the account live in the top bar (PRD UX4,
 * T7.6.8).
 */
export function Sidebar({ extra }: { extra?: ReactNode }) {
  const pathname = usePathname();
  const insets = useSafeAreaInsets();
  const modules = useModuleDestinations();
  return (
    <View
      accessibilityRole="navigation"
      testID="sidebar"
      className="border-r border-border bg-surface"
      style={{ width: layout.sidebarWidth, paddingTop: insets.top, paddingBottom: insets.bottom }}
    >
      <View
        className="justify-center border-b border-border px-4"
        style={{ height: layout.topBarHeight }}
      >
        <Text variant="heading">{APP_NAME}</Text>
      </View>
      <ScrollView contentContainerClassName="gap-0.5 px-2 py-2">
        {[...sidebarDestinations, ...modules].map((d) => (
          <NavItem
            key={d.key}
            destination={d}
            active={isActive(pathname, d.href)}
            variant="sidebar"
          />
        ))}
        {extra}
      </ScrollView>
    </View>
  );
}
