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

import { cx } from "../cx";
import { useEntrance } from "../motion";
import { ThemeScope } from "../ThemeProvider";
import { CardSectionsContext } from "./Card";
import { IconButton } from "./IconButton";
import { Text } from "./Text";
import { ToastOutlet } from "./Toast";

/** Width from which the sheet becomes a centered dialog (tablets, desktop web). */
export const DIALOG_MIN_WIDTH = 768;

export type SheetLayout = "sheet" | "dialog";

/** Share of the window height the sheet may take; longer content scrolls inside it. */
export const SHEET_MAX_HEIGHT = 0.9;

/** Bottom sheet on narrow screens, centered dialog on wide ones (pure; see tests). */
export function sheetLayout(windowWidth: number): SheetLayout {
  return windowWidth >= DIALOG_MIN_WIDTH ? "dialog" : "sheet";
}

/**
 * How the sheet makes room for the keyboard: iOS does not resize a modal for it, Android and web
 * do (pure; see tests).
 */
export function sheetKeyboardBehavior(os: string): "padding" | undefined {
  return os === "ios" ? "padding" : undefined;
}

export interface SheetProps {
  visible: boolean;
  /** Called on backdrop press, the close button and the Android back button. */
  onClose: () => void;
  title: string;
  children: ReactNode;
  /** Optional footer, e.g. confirm/cancel buttons. */
  footer?: ReactNode;
  /** Label of the close button (localised by the caller, T0.4.7). */
  closeLabel?: string;
  /** `wide`: a form with two regions (main and meta fields) gets a wider dialog (PRD UX3). */
  size?: "default" | "wide";
}

/**
 * Modal surface: slides up from the bottom on phones, appears as a dialog on wide screens.
 * Built on React Native's `Modal`, which react-native-web supports (no DOM-only library). It
 * enters with the motion tokens (dialog: scale up; sheet: rise), not the platform's own slide, so
 * it matches the other surfaces and stands still with reduced motion (UX7, T7.6.15).
 */
export function Sheet({
  visible,
  onClose,
  title,
  children,
  footer,
  closeLabel = "Close",
  size = "default",
}: SheetProps) {
  const window = useWindowDimensions();
  const layout = sheetLayout(window.width);
  const dialog = layout === "dialog";
  const progress = useEntrance(visible);
  const enter = dialog
    ? { scale: progress.interpolate({ inputRange: [0, 1], outputRange: [0.96, 1] }) }
    : { translateY: progress.interpolate({ inputRange: [0, 1], outputRange: [32, 0] }) };
  return (
    <Modal
      visible={visible}
      transparent
      animationType="none"
      onRequestClose={onClose}
      statusBarTranslucent
    >
      <ThemeScope>
        <CardSectionsContext.Provider value={false}>
          <KeyboardAvoidingView behavior={sheetKeyboardBehavior(Platform.OS)} style={{ flex: 1 }}>
            <View
              className={cx("flex-1", dialog ? "items-center justify-center p-6" : "justify-end")}
            >
              {/* Animated views take no class names (NativeWind); they carry only the motion. */}
              <Animated.View
                pointerEvents="box-none"
                style={[StyleSheet.absoluteFill, { opacity: progress }]}
              >
                <Pressable
                  testID="sheet-backdrop"
                  accessibilityRole="button"
                  accessibilityLabel={closeLabel}
                  onPress={onClose}
                  className="flex-1 bg-foreground/40"
                />
              </Animated.View>
              <Animated.View
                accessibilityViewIsModal
                aria-modal
                role="dialog"
                aria-label={title}
                style={{
                  width: "100%",
                  alignItems: dialog ? "center" : "stretch",
                  opacity: progress,
                  transform: [enter],
                }}
              >
                <View
                  className={cx(
                    "gap-4 bg-surface-raised p-6",
                    dialog
                      ? cx("w-full rounded-xl", size === "wide" ? "max-w-3xl" : "max-w-lg")
                      : "rounded-t-xl pb-10",
                  )}
                  style={{ maxHeight: window.height * SHEET_MAX_HEIGHT }}
                >
                  <View className="flex-row items-center justify-between gap-4">
                    <Text variant="heading" className="flex-1">
                      {title}
                    </Text>
                    <IconButton icon="close" label={closeLabel} tone="muted" onPress={onClose} />
                  </View>
                  <ScrollView
                    testID="sheet-body"
                    style={{ flexShrink: 1 }}
                    keyboardShouldPersistTaps="handled"
                  >
                    {children}
                  </ScrollView>
                  {footer !== undefined ? (
                    <View className="flex-row justify-end gap-2">{footer}</View>
                  ) : null}
                </View>
              </Animated.View>
            </View>
          </KeyboardAvoidingView>
        </CardSectionsContext.Provider>
        <ToastOutlet />
      </ThemeScope>
    </Modal>
  );
}
