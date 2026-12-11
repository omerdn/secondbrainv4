import type { ReactNode } from "react";
import {
  Animated,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  useWindowDimensions,
  View,
} from "react-native";

import { useEffects } from "../effects";
import { motion, useEntrance } from "../motion";
import { ThemeScope, useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { DIALOG_WINDOW_MIN_WIDTH } from "./Dialog";
import { IconButton } from "./IconButton";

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
}: DrawerProps) {
  const window = useWindowDimensions();
  const c = themes[useScheme()];
  const fx = useEffects();
  const wide = window.width >= DIALOG_WINDOW_MIN_WIDTH;
  const panelWidth = wide ? Math.min(width, window.width) : window.width;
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
            right: 0,
            bottom: 0,
            width: panelWidth,
            backgroundColor: c.surface,
            boxShadow: fx.shadowDrawer,
            transform: [
              {
                translateX: progress.interpolate({
                  inputRange: [0, 1],
                  outputRange: [Math.min(48, panelWidth), 0],
                }),
              },
            ],
            opacity: progress,
          }}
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
            contentContainerStyle={{ padding: 24 }}
            keyboardShouldPersistTaps="handled"
          >
            {children}
          </ScrollView>
          {footer !== undefined ? (
            <View
              style={{ padding: 16, borderTopWidth: 1, borderTopColor: c.divider }}
              className="flex-row items-center justify-end gap-2"
            >
              {footer}
            </View>
          ) : null}
        </Animated.View>
      </ThemeScope>
    </Modal>
  );
}
