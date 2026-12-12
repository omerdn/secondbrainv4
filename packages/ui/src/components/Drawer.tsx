import type { ReactNode } from "react";
import {
  Animated,
  KeyboardAvoidingView,
  Modal,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  useWindowDimensions,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

import { useEffects } from "../effects";
import { motion, useEntrance } from "../motion";
import { ThemeScope, useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { DIALOG_WINDOW_MIN_WIDTH } from "./Dialog";
import { CardSectionsContext } from "./Card";
import { IconButton } from "./IconButton";
import { sheetKeyboardBehavior } from "./Sheet";
import { ToastOutlet } from "./Toast";

export interface DrawerProps {
  visible: boolean;
  /** Backdrop, close button, Esc and the Android back button. */
  onClose: () => void;
  /** Accessible name of the panel. */
  title: string;
  closeLabel: string;
  /** The 64 px header's content left of the close button (breadcrumb, actions). */
  header?: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  /** Panel width on wide screens (design "Görev detayı": 540). */
  width?: number;
  /** `left`: the navigation drawer of narrow screens (PRD UX6); full width is capped there. */
  side?: "left" | "right";
  /** Replaces the 64 px header and the padded body, for panels that draw their own (menus). */
  bare?: boolean;
}

/**
 * A panel from the right (design "Görev detayı", PRD UX3): the page stays visible under a light
 * veil; full screen on narrow screens. Slides in over 240 ms, still with reduced motion.
 */
export function Drawer({
  visible,
  onClose,
  title,
  closeLabel,
  header,
  children,
  footer,
  width = 540,
  side = "right",
  bare = false,
}: DrawerProps) {
  const window = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const c = themes[useScheme()];
  const fx = useEffects();
  const wide = window.width >= DIALOG_WINDOW_MIN_WIDTH;
  const panelWidth =
    side === "left"
      ? Math.min(width, window.width - 56)
      : wide
        ? Math.min(width, window.width)
        : window.width;
  const offset = Math.min(48, panelWidth) * (side === "left" ? -1 : 1);
  const progress = useEntrance(visible, motion.page);
  return (
    <Modal visible={visible} transparent animationType="none" onRequestClose={onClose}>
      <ThemeScope>
        <Animated.View style={[StyleSheet.absoluteFill, { opacity: progress }]}>
          <Pressable
            testID="drawer-backdrop"
            accessibilityRole="button"
            accessibilityLabel={closeLabel}
            onPress={onClose}
            style={[StyleSheet.absoluteFill, { backgroundColor: fx.overlayLight }]}
          />
        </Animated.View>
        <Animated.View
          accessibilityViewIsModal
          aria-modal
          role="dialog"
          aria-label={title}
          style={{
            position: "absolute",
            top: 0,
            bottom: 0,
            ...(side === "left" ? { left: 0 } : { right: 0 }),
            width: panelWidth,
            backgroundColor: c.surface,
            boxShadow: fx.shadowDrawer,
            transform: [
              {
                translateX: progress.interpolate({
                  inputRange: [0, 1],
                  outputRange: [offset, 0],
                }),
              },
            ],
            opacity: progress,
          }}
        >
          {bare ? (
            children
          ) : (
            <KeyboardAvoidingView
              behavior={sheetKeyboardBehavior(Platform.OS)}
              style={{ flex: 1, paddingTop: insets.top }}
            >
              <View
                className="flex-row items-center"
                style={{
                  height: 64,
                  gap: 6,
                  paddingLeft: 24,
                  paddingRight: 16,
                  borderBottomWidth: 1,
                  borderBottomColor: c.divider,
                }}
              >
                <View className="flex-1 flex-row items-center" style={{ gap: 8 }}>
                  {header}
                </View>
                <IconButton icon="close" label={closeLabel} onPress={onClose} />
              </View>
              <ScrollView
                testID="drawer-body"
                style={{ flex: 1 }}
                contentContainerStyle={{
                  padding: wide ? 28 : 20,
                  paddingBottom: 32 + (footer === undefined ? insets.bottom : 0),
                }}
                keyboardShouldPersistTaps="handled"
              >
                <CardSectionsContext.Provider value={true}>{children}</CardSectionsContext.Provider>
              </ScrollView>
              {footer !== undefined ? (
                <View
                  style={{
                    paddingHorizontal: wide ? 24 : 16,
                    paddingTop: 16,
                    paddingBottom: 16 + insets.bottom,
                    borderTopWidth: 1,
                    borderTopColor: c.border,
                    backgroundColor: c["surface-hover"],
                  }}
                  className="flex-row items-center justify-end gap-2"
                >
                  {footer}
                </View>
              ) : null}
            </KeyboardAvoidingView>
          )}
          <ToastOutlet bottom={footer === undefined ? 16 : 92} />
        </Animated.View>
      </ThemeScope>
    </Modal>
  );
}
