import type { ReactNode } from "react";
import {
  KeyboardAvoidingView,
  Modal,
  Platform,
  Pressable,
  ScrollView,
  useWindowDimensions,
  View,
} from "react-native";

import { cx } from "../cx";
import { ThemeScope } from "../ThemeProvider";
import { IconButton } from "./IconButton";
import { Text } from "./Text";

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
 * Built on React Native's `Modal`, which react-native-web supports (no DOM-only library).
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
  return (
    <Modal
      visible={visible}
      transparent
      animationType={dialog ? "fade" : "slide"}
      onRequestClose={onClose}
      statusBarTranslucent
    >
      <ThemeScope>
        <KeyboardAvoidingView behavior={sheetKeyboardBehavior(Platform.OS)} style={{ flex: 1 }}>
          <View
            className={cx("flex-1", dialog ? "items-center justify-center p-6" : "justify-end")}
          >
            <Pressable
              testID="sheet-backdrop"
              accessibilityRole="button"
              accessibilityLabel={closeLabel}
              onPress={onClose}
              className="absolute bottom-0 left-0 right-0 top-0 bg-foreground/40"
            />
            <View
              accessibilityViewIsModal
              aria-modal
              role="dialog"
              aria-label={title}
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
          </View>
        </KeyboardAvoidingView>
      </ThemeScope>
    </Modal>
  );
}
