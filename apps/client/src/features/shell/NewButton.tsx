import {
  Icon,
  Menu,
  StatePressable,
  Text,
  themes,
  useEffects,
  useMenu,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { Platform, View } from "react-native";

import type { CreateKind } from "@/features/create";

const entries: readonly { kind: CreateKind; icon: "task" | "routine" | "goal" }[] = [
  { kind: "task", icon: "task" },
  { kind: "routine", icon: "routine" },
  { kind: "goal", icon: "goal" },
];

/** The list "Yeni ekle" opens: what can be created from anywhere (PRD UX6). */
export function NewMenu({
  visible,
  onClose,
  anchorRef,
  onCreate,
}: {
  visible: boolean;
  onClose: () => void;
  anchorRef: ReturnType<typeof useMenu>["anchorRef"];
  onCreate: (kind: CreateKind) => void;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  return (
    <Menu
      visible={visible}
      onClose={onClose}
      anchorRef={anchorRef}
      label={t("shell.new")}
      entries={entries.map((e) => ({
        label: t(`shell.newKinds.${e.kind}`),
        icon: <Icon icon={e.icon} size={16} color={c["ink-muted"]} />,
        onPress: () => onCreate(e.kind),
      }))}
    />
  );
}

/**
 * The sidebar's primary button (design: Sidebar): "Yeni ekle" with its "N" shortcut. Opens a
 * menu of what to create; the creation windows themselves belong to their features.
 */
export function NewButton({
  onCreate,
  showShortcut = true,
}: {
  onCreate: (kind: CreateKind) => void;
  /** The "N" hint; off where there is no keyboard (the phone drawer). */
  showShortcut?: boolean;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const fx = useEffects();
  const menu = useMenu();
  return (
    <View ref={menu.anchorRef} collapsable={false}>
      <StatePressable
        testID="new-button"
        accessibilityRole="button"
        accessibilityLabel={t("shell.new")}
        accessibilityHint={t("shell.newHint")}
        aria-haspopup="menu"
        accessibilityState={{ expanded: menu.open }}
        onPress={menu.show}
        className="flex-row items-center justify-center"
        style={({ hovered, pressed }) => ({
          height: 44,
          gap: 8,
          borderRadius: 12,
          backgroundColor: pressed ? c["primary-active"] : hovered ? c["primary-hover"] : c.primary,
          boxShadow: hovered ? fx.shadowPrimaryHover : undefined,
          transform: pressed ? [{ scale: 0.97 }] : undefined,
          ...webTransition(),
        })}
      >
        <Icon icon="add" size={18} strokeWidth={2.2} color={c["on-primary"]} />
        <Text weight={600} tone="inherit" style={{ color: c["on-primary"] }}>
          {t("shell.new")}
        </Text>
        {showShortcut && Platform.OS === "web" ? (
          <View
            aria-hidden
            style={{
              backgroundColor: "rgba(255,255,255,0.18)",
              borderRadius: 6,
              paddingHorizontal: 6,
              paddingVertical: 1,
            }}
          >
            <Text
              variant="meta"
              weight={600}
              tone="inherit"
              style={{ color: c["on-primary"], fontSize: 12 }}
            >
              N
            </Text>
          </View>
        ) : null}
      </StatePressable>
      <NewMenu
        visible={menu.open}
        onClose={menu.hide}
        anchorRef={menu.anchorRef}
        onCreate={onCreate}
      />
    </View>
  );
}
