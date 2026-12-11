import { IconButton, type IconMeaning, layout, themes, useScheme } from "@secondbrain/ui";
import { type Href, usePathname, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useNavBadge } from "./badges";
import { isActive, type Section } from "./nav";
import { SearchEntry } from "./SearchEntry";
import { type ShellAccount, UserMenu } from "./UserMenu";

/** What sits on the right of the top bar on wide screens, in order (PRD UX6, E7.8). */
export const topBarDestinations: readonly {
  key: Extract<Section, "calendar" | "notifications">;
  href: string;
  icon: IconMeaning;
}[] = [
  { key: "calendar", href: "/calendar", icon: "calendar" },
  { key: "notifications", href: "/notifications", icon: "notifications" },
];

/**
 * The row above every screen (design: Topbar; PRD UX6). Wide: search (⌘K) on the left; calendar,
 * notifications (a dot while unread) and the account menu on the right. Phones keep their tab
 * bar; their row has search, notifications and the account menu only.
 */
export function TopBar({
  compact,
  account,
  onSearch,
  onSignOut,
}: {
  compact: boolean;
  account: ShellAccount | null;
  onSearch?: () => void;
  onSignOut: () => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const shown = compact
    ? topBarDestinations.filter((d) => d.key === "notifications")
    : topBarDestinations;
  return (
    <View
      accessibilityLabel={t("shell.topBar")}
      testID="top-bar"
      className="flex-row items-center"
      style={
        compact
          ? { gap: 4, paddingHorizontal: 16, paddingTop: 8 }
          : {
              height: layout.topBarHeight,
              gap: 4,
              paddingHorizontal: 40,
              backgroundColor: c.bg,
              borderBottomWidth: 1,
              borderBottomColor: c.border,
            }
      }
    >
      <View
        className="flex-1"
        style={compact ? undefined : { flexGrow: 10, maxWidth: 480, marginRight: 12 }}
      >
        {onSearch === undefined ? null : (
          <SearchEntry onPress={onSearch} variant={compact ? "bar" : "top"} />
        )}
      </View>
      {compact ? null : <View className="flex-1" />}
      {shown.map((d) => (
        <TopBarLink key={d.key} destination={d} />
      ))}
      {account === null ? null : (
        <View style={compact ? undefined : { marginLeft: 8 }}>
          <UserMenu account={account} onSignOut={onSignOut} compact={compact} />
        </View>
      )}
    </View>
  );
}

function TopBarLink({ destination }: { destination: (typeof topBarDestinations)[number] }) {
  const { t } = useTranslation();
  const router = useRouter();
  const pathname = usePathname();
  const count = useNavBadge(destination.key);
  const name = t(`nav.${destination.key}`);
  const c = themes[useScheme()];
  const label =
    count > 0 && destination.key === "notifications"
      ? t("shell.notificationsUnread", { count })
      : name;
  return (
    <View className="relative">
      <IconButton
        testID={`top-bar-${destination.key}`}
        icon={destination.icon}
        label={label}
        size="lg"
        selected={isActive(pathname, destination.href)}
        onPress={() => {
          const href = destination.href as Href;
          router.navigate(href);
        }}
      />
      {count > 0 ? (
        // Design: a quiet dot; the count is in the button's name.
        <View
          testID={`nav-badge-${destination.key}`}
          pointerEvents="none"
          className="absolute"
          style={{
            top: 12,
            right: 13,
            width: 8,
            height: 8,
            borderRadius: 4,
            backgroundColor: c.danger,
            boxShadow: `0 0 0 2px ${c.bg}`,
          }}
        />
      ) : null}
    </View>
  );
}
