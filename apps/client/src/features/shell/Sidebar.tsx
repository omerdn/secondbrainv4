import { Icon, layout, Text, themes, useScheme } from "@secondbrain/ui";
import { usePathname } from "expo-router";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ScrollView, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import type { CreateKind } from "@/features/create";
import { APP_NAME } from "@/lib/app-info";

import { useModuleDestinations } from "./moduleNav";
import { type Destination, groupDestinations, isActive, sidebarGroups } from "./nav";
import { NavItem } from "./NavItem";
import { NewButton } from "./NewButton";

/**
 * Left navigation (design: Sidebar; PRD UX6): the mark, "Yeni ekle", three labelled groups
 * (Odak, Takip, Düzen) and, quietly at the bottom, archive and trash. Modules join Takip;
 * pinned views follow Düzen. On narrow screens the same content fills the drawer.
 */
export function SidebarContent({
  extra,
  onCreate,
  onNavigate,
}: {
  extra?: ReactNode;
  onCreate?: (kind: CreateKind) => void;
  onNavigate?: () => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const pathname = usePathname();
  const modules = useModuleDestinations();
  const entries = (list: readonly Destination[]) =>
    list.map((d) => (
      <NavItem
        key={d.key}
        destination={d}
        active={isActive(pathname, d.href)}
        variant="sidebar"
        {...(onNavigate === undefined ? {} : { onNavigate })}
      />
    ));
  return (
    <ScrollView
      contentContainerStyle={{
        paddingTop: 20,
        paddingBottom: 24,
        paddingHorizontal: 16,
        gap: 24,
        flexGrow: 1,
      }}
    >
      <View
        className="flex-row items-center"
        style={{ gap: 10, paddingVertical: 4, paddingHorizontal: 8 }}
      >
        <View
          className="items-center justify-center"
          style={{ width: 32, height: 32, borderRadius: 10, backgroundColor: c.primary }}
        >
          <Icon icon="logo" size={18} strokeWidth={2.2} color={c["on-primary"]} />
        </View>
        <Text
          variant="display"
          style={{ fontSize: 20, lineHeight: 28, letterSpacing: -0.2 }}
          weight={700}
        >
          {APP_NAME}
        </Text>
      </View>
      {onCreate === undefined ? null : (
        <NewButton onCreate={onCreate} showShortcut={onNavigate === undefined} />
      )}
      <View style={{ gap: 20 }}>
        {sidebarGroups.map((group) => (
          <View key={group} style={{ gap: 2 }} testID={`nav-group-${group}`}>
            <Text
              variant="eyebrow"
              tone="subtle"
              accessibilityRole="header"
              style={{ paddingHorizontal: 12, paddingBottom: 6 }}
            >
              {t(`shell.groups.${group}`)}
            </Text>
            {entries(groupDestinations(group))}
            {group === "track"
              ? modules.map((d) => (
                  <NavItem
                    key={d.key}
                    destination={d}
                    active={isActive(pathname, d.href)}
                    variant="sidebar"
                    {...(onNavigate === undefined ? {} : { onNavigate })}
                  />
                ))
              : null}
            {group === "organize" ? extra : null}
          </View>
        ))}
      </View>
      <View className="flex-1" />
      <View style={{ gap: 2, borderTopWidth: 1, borderTopColor: c.border, paddingTop: 12 }}>
        {groupDestinations("bottom").map((d) => (
          <NavItem
            key={d.key}
            destination={d}
            active={isActive(pathname, d.href)}
            variant="quiet"
            {...(onNavigate === undefined ? {} : { onNavigate })}
          />
        ))}
      </View>
    </ScrollView>
  );
}

/** The sidebar from the `md` breakpoint on (web, desktop, tablets). */
export function Sidebar({
  extra,
  onCreate,
}: {
  extra?: ReactNode;
  onCreate?: (kind: CreateKind) => void;
}) {
  const insets = useSafeAreaInsets();
  const c = themes[useScheme()];
  return (
    <View
      accessibilityRole="navigation"
      testID="sidebar"
      style={{
        width: layout.sidebarWidth,
        paddingTop: insets.top,
        paddingBottom: insets.bottom,
        backgroundColor: c["surface-2"],
      }}
    >
      <SidebarContent extra={extra} {...(onCreate === undefined ? {} : { onCreate })} />
    </View>
  );
}
