import {
  Badge,
  cx,
  Icon,
  StatePressable,
  Text,
  themes,
  useEffects,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { type Href, Link, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useNavBadge } from "./badges";
import type { Destination, ModuleDestination } from "./nav";

/**
 * A navigation entry (design: Sidebar, Bugün mobil). Sidebar and list entries are links (on the
 * web a real `<a href>`: new tab, middle click); bottom tabs are `tab`s that switch sections.
 * Hover only changes the look (ADR-0012, UX14).
 */
export function NavItem({
  destination,
  active,
  variant,
  onNavigate,
}: {
  destination: Destination | ModuleDestination;
  active: boolean;
  /** `quiet`: the sidebar's bottom entries (archive, trash): 36 px, smaller text. */
  variant: "sidebar" | "quiet" | "tab" | "list";
  /** After following the link, e.g. to close the narrow-screen drawer. */
  onNavigate?: () => void;
}) {
  const c = themes[useScheme()];
  const fx = useEffects();
  const { t } = useTranslation();
  const isModule = "label" in destination;
  const label = isModule ? destination.label : t(`nav.${destination.key}`);
  const badge = useNavBadge(isModule ? null : destination.key);
  const router = useRouter();
  const href = destination.href as Href;
  const tab = variant === "tab";
  const quiet = variant === "quiet";
  const badgeText = badge > 99 ? "99+" : String(badge);
  // The count is in the name too: a badge alone is only seen, not heard.
  const spoken =
    badge === 0
      ? label
      : !isModule && destination.key === "friends"
        ? t("shell.friendsRequests", { count: badge })
        : !isModule && destination.key === "notifications"
          ? t("shell.notificationsUnread", { count: badge })
          : `${label}, ${badge}`;
  const item = (
    <StatePressable
      accessibilityRole={tab ? "tab" : "link"}
      onPress={
        tab
          ? () => router.navigate(href)
          : onNavigate === undefined
            ? undefined
            : () => onNavigate()
      }
      accessibilityLabel={spoken}
      accessibilityState={{ selected: active }}
      aria-current={active ? "page" : undefined}
      className={cx(
        tab ? "flex-1 items-center justify-center" : "flex-row items-center",
        variant === "list" && "py-3",
      )}
      stateStyle={({ hovered, pressed }) =>
        tab
          ? { height: 52, gap: 2, opacity: pressed ? 0.7 : 1 }
          : {
              height: variant === "list" ? undefined : quiet ? 36 : 40,
              gap: 12,
              paddingHorizontal: 12,
              borderRadius: 10,
              backgroundColor: active
                ? c.surface
                : pressed
                  ? c["surface-pressed"]
                  : hovered
                    ? c["surface-hover"]
                    : "transparent",
              boxShadow: active && !quiet ? fx.shadowCard : undefined,
              ...webTransition(),
            }
      }
    >
      <View>
        <Icon
          icon={destination.icon}
          size={tab ? 22 : quiet ? 16 : 18}
          strokeWidth={tab && active ? 2 : 1.8}
          color={active ? c.primary : tab ? c["ink-subtle"] : quiet ? c["ink-muted"] : c["ink-2"]}
        />
        {tab && badge > 0 ? (
          <View
            testID={`nav-badge-${destination.key}`}
            className="absolute -right-2 -top-1"
            style={{ minWidth: 8 }}
          >
            <Badge label={badgeText} tone="danger" />
          </View>
        ) : null}
      </View>
      <Text
        variant={tab ? "eyebrow" : quiet ? "small" : "body"}
        numberOfLines={1}
        weight={active ? (tab ? 700 : 600) : tab ? 600 : quiet ? 400 : 500}
        tone="inherit"
        className={tab ? undefined : "flex-1"}
        style={{
          color: active
            ? tab
              ? c.primary
              : c.ink
            : tab
              ? c["ink-subtle"]
              : quiet
                ? c["ink-muted"]
                : c["ink-2"],
          ...(tab ? { textTransform: "none", letterSpacing: 0 } : {}),
        }}
      >
        {label}
      </Text>
      {!tab && badge > 0 ? (
        <View testID={`nav-badge-${destination.key}`}>
          <Badge label={badgeText} />
        </View>
      ) : null}
    </StatePressable>
  );
  return tab ? (
    item
  ) : (
    <Link href={href} asChild>
      {item}
    </Link>
  );
}
