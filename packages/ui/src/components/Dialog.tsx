import { type ComponentRef, type ReactNode, useEffect, useRef } from "react";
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

import { useEffects } from "../effects";
import { motion, useEntrance } from "../motion";
import { ThemeScope, useScheme } from "../ThemeProvider";
import { themes } from "../tokens";
import { Button } from "./Button";
import { CardSectionsContext } from "./Card";
import { IconButton } from "./IconButton";
import { sheetKeyboardBehavior } from "./Sheet";
import { Text } from "./Text";
import { ToastOutlet } from "./Toast";

/** From this width on a dialog floats as a window; below it fills the screen (PRD UX4). */
export const DIALOG_WINDOW_MIN_WIDTH = 768;

export interface DialogProps {
  visible: boolean;
  /** Backdrop, close button, Esc and the Android back button. */
  onClose: () => void;
  title: string;
  /** A quiet line beside the title, e.g. "Gelen kutusuna eklenecek". */
  subtitle?: string;
  children: ReactNode;
  footer?: ReactNode;
  closeLabel: string;
  /** A tile before the title, e.g. the routine's icon (design "Yeni rutin"). */
  icon?: ReactNode;
  /** Window width on wide screens (design "Yeni görev": 600). */
  width?: number;
}

/**
 * A window over the page (design "Yeni görev"): 20 px corners, 24/64 shadow, dimmed page,
 * 88 px from the top on wide screens; full screen on narrow ones. Enters in 200 ms.
 */
export function Dialog({
  visible,
  onClose,
  title,
  subtitle,
  icon,
  children,
  footer,
  closeLabel,
  width = 600,
}: DialogProps) {
  const window = useWindowDimensions();
  const c = themes[useScheme()];
  const fx = useEffects();
  const floating = window.width >= DIALOG_WINDOW_MIN_WIDTH;
  const progress = useEntrance(visible, motion.base);
  return (
    <Modal visible={visible} transparent animationType="none" onRequestClose={onClose}>
      <ThemeScope>
        <CardSectionsContext.Provider value={false}>
          <KeyboardAvoidingView behavior={sheetKeyboardBehavior(Platform.OS)} style={{ flex: 1 }}>
            <Animated.View
              pointerEvents="box-none"
              style={[StyleSheet.absoluteFill, { opacity: progress }]}
            >
              <Pressable
                testID="dialog-backdrop"
                accessibilityRole="button"
                accessibilityLabel={closeLabel}
                onPress={onClose}
                style={[StyleSheet.absoluteFill, { backgroundColor: fx.overlay }]}
              />
            </Animated.View>
            <View
              pointerEvents="box-none"
              style={{ flex: 1, alignItems: "center", paddingTop: floating ? 88 : 0 }}
            >
              <Animated.View
                accessibilityViewIsModal
                aria-modal
                role="dialog"
                aria-label={title}
                style={{
                  width: floating ? Math.min(width, window.width - 48) : "100%",
                  maxHeight: floating ? window.height - 88 - 24 : "100%",
                  flex: floating ? undefined : 1,
                  backgroundColor: c.surface,
                  borderRadius: floating ? 20 : 0,
                  boxShadow: fx.shadowModal,
                  opacity: progress,
                  transform: [
                    { scale: progress.interpolate({ inputRange: [0, 1], outputRange: [0.97, 1] }) },
                  ],
                }}
              >
                <View
                  className="flex-row items-center"
                  style={{ gap: 12, paddingTop: 20, paddingRight: 20, paddingLeft: 28 }}
                >
                  {icon}
                  <Text variant="section" accessibilityRole="header" style={{ fontSize: 22 }}>
                    {title}
                  </Text>
                  {subtitle !== undefined ? (
                    <Text
                      variant="meta"
                      tone="muted"
                      weight={400}
                      numberOfLines={1}
                      className="flex-1"
                    >
                      {subtitle}
                    </Text>
                  ) : (
                    <View className="flex-1" />
                  )}
                  <IconButton icon="close" label={closeLabel} onPress={onClose} />
                </View>
                <ScrollView
                  testID="dialog-body"
                  style={{ flexShrink: 1 }}
                  contentContainerStyle={{ paddingHorizontal: 28, paddingVertical: 16 }}
                  keyboardShouldPersistTaps="handled"
                >
                  {children}
                </ScrollView>
                {footer !== undefined ? (
                  <View
                    className="flex-row items-center justify-end"
                    style={{
                      gap: 8,
                      paddingHorizontal: 28,
                      paddingVertical: 16,
                      borderTopWidth: 1,
                      borderTopColor: c.border,
                      backgroundColor: c["surface-hover"],
                      borderBottomLeftRadius: floating ? 20 : 0,
                      borderBottomRightRadius: floating ? 20 : 0,
                    }}
                  >
                    {footer}
                  </View>
                ) : null}
              </Animated.View>
            </View>
          </KeyboardAvoidingView>
        </CardSectionsContext.Provider>
        <ToastOutlet />
      </ThemeScope>
    </Modal>
  );
}

export interface ConfirmDialogProps {
  visible: boolean;
  onCancel: () => void;
  onConfirm: () => void;
  /** The question: "“Sürüyor” sütunu silinsin mi?" */
  title: string;
  /** What happens and that it cannot be undone. */
  message: string;
  confirmLabel: string;
  cancelLabel: string;
  /** Default `danger`: confirmation dialogs are for what cannot be undone (principle 3). */
  tone?: "danger" | "primary";
  loading?: boolean;
}

/**
 * Asks before an irreversible action, and only then (principle 3). Keyboard focus starts on
 * the cancel button, so Enter never destroys by accident.
 */
export function ConfirmDialog({
  visible,
  onCancel,
  onConfirm,
  title,
  message,
  confirmLabel,
  cancelLabel,
  tone = "danger",
  loading = false,
}: ConfirmDialogProps) {
  const c = themes[useScheme()];
  const fx = useEffects();
  const window = useWindowDimensions();
  const progress = useEntrance(visible, motion.base);
  const cancelRef = useRef<ComponentRef<typeof View> | null>(null);
  useEffect(() => {
    if (!visible) return;
    const id = setTimeout(
      () => (cancelRef.current as { focus?: () => void } | null)?.focus?.(),
      motion.base,
    );
    return () => clearTimeout(id);
  }, [visible]);
  return (
    <Modal visible={visible} transparent animationType="none" onRequestClose={onCancel}>
      <ThemeScope>
        <CardSectionsContext.Provider value={false}>
          <Animated.View style={[StyleSheet.absoluteFill, { opacity: progress }]}>
            <View style={[StyleSheet.absoluteFill, { backgroundColor: fx.overlay }]} />
          </Animated.View>
          <View
            pointerEvents="box-none"
            style={{ flex: 1, alignItems: "center", justifyContent: "center", padding: 24 }}
          >
            <Animated.View
              accessibilityViewIsModal
              aria-modal
              role="alertdialog"
              aria-label={title}
              style={{
                width: Math.min(400, window.width - 48),
                gap: 8,
                padding: 18,
                borderRadius: 16,
                backgroundColor: c.surface,
                boxShadow: fx.shadowDialog,
                opacity: progress,
                transform: [
                  { scale: progress.interpolate({ inputRange: [0, 1], outputRange: [0.97, 1] }) },
                ],
              }}
            >
              <Text variant="section" style={{ fontSize: 17, lineHeight: 24, letterSpacing: 0 }}>
                {title}
              </Text>
              <Text variant="meta" tone="muted" weight={400}>
                {message}
              </Text>
              <View className="flex-row justify-end" style={{ gap: 6, marginTop: 6 }}>
                <Button
                  ref={cancelRef}
                  title={cancelLabel}
                  variant="quiet"
                  size="sm"
                  onPress={onCancel}
                />
                <Button
                  title={confirmLabel}
                  variant={tone === "danger" ? "danger" : "primary"}
                  size="sm"
                  loading={loading}
                  onPress={onConfirm}
                />
              </View>
            </Animated.View>
          </View>
        </CardSectionsContext.Provider>
      </ThemeScope>
    </Modal>
  );
}
