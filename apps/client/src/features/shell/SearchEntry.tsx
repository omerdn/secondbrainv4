import { cx, Icon, StatePressable, Text, themes, useScheme, webTransition } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { Platform, View } from "react-native";

/**
 * The touchable way into global search (T2.7.6), drawn as the design's search field: 44 px,
 * a search icon, a placeholder and the ⌘K hint on the web. Pressing it opens the search window.
 */
export function SearchEntry({ onPress, variant }: { onPress: () => void; variant: "top" | "bar" }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  return (
    <StatePressable
      accessibilityRole="button"
      accessibilityLabel={t("search.open")}
      onPress={onPress}
      className={cx("flex-row items-center")}
      style={({ hovered, pressed }) => ({
        height: 44,
        gap: 10,
        paddingLeft: 14,
        paddingRight: 12,
        borderRadius: 12,
        borderWidth: 1,
        borderColor: hovered ? c["border-hover"] : c.border,
        backgroundColor: pressed ? c["surface-2"] : hovered ? c["surface-hover"] : c.surface,
        ...webTransition(),
      })}
    >
      <Icon icon="search" size={18} strokeWidth={2} color={c["ink-subtle"]} />
      <View className="flex-1">
        <Text tone="subtle" numberOfLines={1}>
          {t("search.placeholderShort")}
        </Text>
      </View>
      {Platform.OS === "web" && variant === "top" ? (
        <View
          aria-hidden
          style={{
            backgroundColor: c["surface-2"],
            borderRadius: 6,
            paddingHorizontal: 7,
            paddingVertical: 2,
          }}
        >
          <Text variant="meta" weight={600} tone="muted" style={{ fontSize: 12 }}>
            {t("search.shortcut")}
          </Text>
        </View>
      ) : null}
    </StatePressable>
  );
}
