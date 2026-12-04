import { IconButton, type IconMeaning, layout } from "@secondbrain/ui";
import { type Href, usePathname, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useNavBadge } from "./badges";
import { isActive, type Section } from "./nav";
import { SearchEntry } from "./SearchEntry";
import { type ShellAccount, UserMenu } from "./UserMenu";

/** What sits on the right of the top bar on wide screens, in order (PRD UX4, T7.6.8). */
export const topBarDestinations: readonly {
  key: Extract<Section, "calendar" | "friends" | "notifications">;
  href: string;
  icon: IconMeaning;
}[] = [
  { key: "calendar", href: "/calendar", icon: "calendar" },
  { key: "friends", href: "/friends", icon: "friends" },
  { key: "notifications", href: "/notifications", icon: "notifications" },
];

/**
 * The row above every screen (PRD UX4, T7.6.8). Wide: search on the left; calendar, friends,
 * notifications (with live counts) and the account menu on the right. Phones keep their tab bar
 * and "More"; their row has search, notifications and the account menu only.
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
  const shown = compact
    ? topBarDestinations.filter((d) => d.key === "notifications")
    : topBarDestinations;
  return (
    <View
      accessibilityLabel={t("shell.topBar")}
      testID="top-bar"
      className={
        compact
          ? "flex-row items-center gap-1 px-4 pt-2"
          : "flex-row items-center gap-2 border-b border-border bg-background px-4"
      }
      style={compact ? undefined : { height: layout.topBarHeight }}
    >
      <View className={compact ? "flex-1" : "max-w-md flex-1"}>
        {onSearch === undefined ? null : (
          <SearchEntry onPress={onSearch} variant={compact ? "bar" : "top"} />
        )}
      </View>
      {compact ? null : <View className="flex-1" />}
      {shown.map((d) => (
        <TopBarLink key={d.key} destination={d} />
      ))}
      {account === null ? null : (
        <UserMenu account={account} onSignOut={onSignOut} compact={compact} />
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
  const label =
    count === 0
      ? name
      : destination.key === "notifications"
        ? t("shell.notificationsUnread", { count })
        : destination.key === "friends"
          ? t("shell.friendsRequests", { count })
          : name;
  return (
    <IconButton
      testID={`top-bar-${destination.key}`}
      icon={destination.icon}
      label={label}
      badge={count}
      selected={isActive(pathname, destination.href)}
      onPress={() => {
        const href = destination.href as Href;
        router.navigate(href);
      }}
    />
  );
}
