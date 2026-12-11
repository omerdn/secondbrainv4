import {
  Avatar,
  Button,
  cx,
  Icon,
  IconButton,
  StatePressable,
  Text,
  themes,
  ThemeScope,
  useEntrance,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { type Href, useRouter } from "expo-router";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { Animated, Modal, Pressable, StyleSheet, View } from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { useSettingsModal } from "@/lib/settings";

/** Who is signed in, as the shell shows it. */
export interface ShellAccount {
  name: string;
  email: string;
  avatarUrl?: string | null;
}

/**
 * The account entry of the top bar (PRD UX4, T7.6.8): the user's name opens a small menu with
 * settings, notification preferences and sign-out. Sign-out asks first. Press-driven only, no
 * hover (ADR-0012); the menu is a modal so screen readers stay inside it.
 */
export function UserMenu({
  account,
  onSignOut,
  compact = false,
}: {
  account: ShellAccount;
  onSignOut: () => void;
  /** Phones: the avatar alone, without the name. */
  compact?: boolean;
}) {
  const { t } = useTranslation();
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const [open, setOpen] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const close = () => {
    setOpen(false);
    setConfirming(false);
  };
  const { open: openSettings } = useSettingsModal();
  const go = (path: string) => {
    close();
    const href = path as Href;
    router.navigate(href);
  };
  const label = t("shell.userMenu", { name: account.name });
  const colors = themes[useScheme()];
  return (
    <>
      {compact ? (
        <IconButton icon="person" label={label} onPress={() => setOpen(true)} selected={open} />
      ) : (
        <StatePressable
          accessibilityRole="button"
          accessibilityLabel={label}
          accessibilityState={{ expanded: open }}
          onPress={() => setOpen(true)}
          className="flex-row items-center"
          style={({ hovered, pressed }) => ({
            height: 44,
            gap: 10,
            paddingLeft: 4,
            paddingRight: 8,
            borderRadius: 12,
            backgroundColor: pressed
              ? colors["surface-pressed"]
              : hovered || open
                ? colors["surface-2"]
                : "transparent",
            ...webTransition(),
          })}
        >
          <Avatar name={account.name} url={account.avatarUrl} size="sm" />
          <Text numberOfLines={1} weight={600} style={{ maxWidth: 160 }}>
            {account.name}
          </Text>
          <Icon icon="expand" size={16} strokeWidth={2} color={colors["ink-muted"]} />
        </StatePressable>
      )}
      <Modal transparent visible={open} onRequestClose={close} animationType="none">
        <ThemeScope>
          <Pressable
            testID="user-menu-backdrop"
            accessibilityElementsHidden
            importantForAccessibility="no"
            onPress={close}
            style={StyleSheet.absoluteFill}
          />
          <MenuPanel top={insets.top + 52}>
            <View accessibilityViewIsModal aria-modal role="menu" className="gap-1 p-2">
              <View className="flex-row items-center gap-3 px-2 pb-2 pt-1">
                <Avatar name={account.name} url={account.avatarUrl} size="md" />
                <View className="flex-1">
                  <Text numberOfLines={1} className="font-semibold">
                    {account.name}
                  </Text>
                  <Text variant="caption" tone="muted" numberOfLines={1}>
                    {account.email}
                  </Text>
                </View>
              </View>
              <View className="h-px bg-border" />
              {confirming ? (
                <View className="gap-3 p-2">
                  <View className="gap-1">
                    <Text className="font-semibold">{t("shell.signOutConfirm")}</Text>
                    <Text variant="caption" tone="muted">
                      {t("shell.signOutHint")}
                    </Text>
                  </View>
                  <View className="flex-row justify-end gap-2">
                    <Button
                      title={t("shell.cancel")}
                      variant="ghost"
                      onPress={() => setConfirming(false)}
                    />
                    <Button
                      title={t("auth.session.signOut")}
                      variant="danger"
                      onPress={() => {
                        close();
                        onSignOut();
                      }}
                    />
                  </View>
                </View>
              ) : (
                <>
                  <MenuItem
                    icon="settings"
                    label={t("nav.settings")}
                    onPress={() => {
                      close();
                      openSettings();
                    }}
                  />
                  <MenuItem
                    icon="notifications"
                    label={t("shell.notificationPrefs")}
                    onPress={() => go("/notifications/preferences")}
                  />
                  <View className="h-px bg-border" />
                  <MenuItem
                    icon="signOut"
                    label={t("auth.session.signOut")}
                    danger
                    onPress={() => setConfirming(true)}
                  />
                </>
              )}
            </View>
          </MenuPanel>
        </ThemeScope>
      </Modal>
    </>
  );
}

/** The menu card under the top bar's right edge; fades and drops in (transitions.dev dropdown). */
function MenuPanel({ top, children }: { top: number; children: ReactNode }) {
  const progress = useEntrance(true);
  return (
    <Animated.View
      style={{
        position: "absolute",
        top,
        right: 12,
        width: 280,
        maxWidth: "92%",
        opacity: progress,
        transform: [
          { translateY: progress.interpolate({ inputRange: [0, 1], outputRange: [-6, 0] }) },
          { scale: progress.interpolate({ inputRange: [0, 1], outputRange: [0.97, 1] }) },
        ],
      }}
    >
      <View className="rounded-lg border border-border bg-surface shadow-lg">{children}</View>
    </Animated.View>
  );
}

function MenuItem({
  icon,
  label,
  onPress,
  danger = false,
}: {
  icon: "settings" | "notifications" | "signOut";
  label: string;
  onPress: () => void;
  danger?: boolean;
}) {
  return (
    <Pressable
      accessibilityRole="menuitem"
      accessibilityLabel={label}
      onPress={onPress}
      className="min-h-10 flex-row items-center gap-3 rounded-md px-2 py-2 active:bg-surface-raised"
    >
      <Icon icon={icon} size={18} tone={danger ? "danger" : "muted"} />
      <Text className={cx(danger && "text-danger")}>{label}</Text>
    </Pressable>
  );
}
