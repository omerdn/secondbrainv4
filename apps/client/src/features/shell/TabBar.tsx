import {
  Badge,
  Icon,
  layout,
  StatePressable,
  Text,
  themes,
  useEffects,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { usePathname } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { useNavBadge } from "./badges";
import { activeTab, tabs } from "./nav";
import { NavItem } from "./NavItem";

/**
 * Bottom tabs below the `md` breakpoint (design: Bugün mobil): two tabs, the round "+" in the
 * middle, two tabs. "Daha fazla" opens the navigation drawer (PRD UX6).
 */
export function TabBar({
  onNew,
  onMore,
  moreOpen,
}: {
  onNew?: () => void;
  onMore: () => void;
  moreOpen: boolean;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const fx = useEffects();
  const active = activeTab(usePathname());
  const insets = useSafeAreaInsets();
  const half = Math.ceil(tabs.length / 2);
  const tab = (d: (typeof tabs)[number]) =>
    d.key === "more" ? (
      <MoreTab key={d.key} active={moreOpen || active === "more"} onPress={onMore} />
    ) : (
      <NavItem key={d.key} destination={d} active={active === d.key} variant="tab" />
    );
  return (
    <View
      accessibilityRole="tablist"
      testID="tab-bar"
      className="flex-row items-start"
      style={{
        minHeight: layout.tabBarHeight + insets.bottom,
        paddingTop: 8,
        paddingBottom: insets.bottom,
        backgroundColor: c.surface,
        borderTopWidth: 1,
        borderTopColor: c.border,
      }}
    >
      {tabs.slice(0, half).map(tab)}
      {onNew === undefined ? null : (
        <View className="flex-1 items-center">
          <StatePressable
            testID="tab-new"
            accessibilityRole="button"
            accessibilityLabel={t("shell.new")}
            aria-haspopup="menu"
            onPress={onNew}
            className="items-center justify-center"
            style={({ pressed }) => ({
              width: 56,
              height: 56,
              marginTop: -24,
              borderRadius: 999,
              borderWidth: 4,
              borderColor: c.bg,
              backgroundColor: pressed ? c["primary-active"] : c.primary,
              boxShadow: fx.shadowPopover,
              transform: pressed ? [{ scale: 0.94 }] : undefined,
              ...webTransition(),
            })}
          >
            <Icon icon="add" size={24} strokeWidth={2.4} color={c["on-primary"]} />
          </StatePressable>
        </View>
      )}
      {tabs.slice(half).map(tab)}
    </View>
  );
}

function MoreTab({ active, onPress }: { active: boolean; onPress: () => void }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  // Friend requests and unread notifications live behind "Daha fazla" on phones.
  const badge = useNavBadge("more");
  return (
    <StatePressable
      accessibilityRole="tab"
      accessibilityLabel={badge > 0 ? `${t("nav.more")}, ${badge}` : t("nav.more")}
      accessibilityState={{ selected: active }}
      aria-haspopup="dialog"
      onPress={onPress}
      className="flex-1 items-center justify-center"
      style={({ pressed }) => ({ height: 52, gap: 2, opacity: pressed ? 0.7 : 1 })}
    >
      <View>
        <Icon icon="more" size={22} color={active ? c.primary : c["ink-subtle"]} />
        {badge > 0 ? (
          <View testID="nav-badge-more" className="absolute -right-2 -top-1">
            <Badge label={badge > 99 ? "99+" : String(badge)} tone="danger" />
          </View>
        ) : null}
      </View>
      <Text
        variant="eyebrow"
        weight={active ? 700 : 600}
        tone="inherit"
        numberOfLines={1}
        style={{
          color: active ? c.primary : c["ink-subtle"],
          textTransform: "none",
          letterSpacing: 0,
        }}
      >
        {t("nav.more")}
      </Text>
    </StatePressable>
  );
}
