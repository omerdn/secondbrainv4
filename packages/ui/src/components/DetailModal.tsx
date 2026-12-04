import { type ReactNode, useEffect, useRef } from "react";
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

import { cx } from "../cx";
import { duration, easing, useReducedMotion } from "../motion";
import { ThemeScope } from "../ThemeProvider";
import { IconButton } from "./IconButton";
import { sheetKeyboardBehavior } from "./Sheet";
import { Text } from "./Text";

/** Width from which a detail is a centered panel over the screen instead of a full-screen page. */
export const DETAIL_PANEL_MIN_WIDTH = 768;
/** Widest the panel grows; wide enough for two columns of fields (PRD UX4). */
export const DETAIL_PANEL_MAX_WIDTH = 1040;

export interface DetailModalProps {
  visible: boolean;
  onClose: () => void;
  /** Heading of the panel; empty while the item loads. */
  title: string;
  closeLabel: string;
  /** Actions next to the close button (members, settings… T7.6.6). */
  actions?: ReactNode;
  children: ReactNode;
}

/**
 * An item's detail over the current screen (PRD UX3, ADR-0028): a centered panel on wide screens,
 * a full-screen page on phones. Escape, the backdrop, the close button and the Android back button
 * close it. Opens with the transitions.dev modal motion (scale up, softer close); no motion when
 * the system asks for less (UX7).
 */
export function DetailModal({
  visible,
  onClose,
  title,
  closeLabel,
  actions,
  children,
}: DetailModalProps) {
  const window = useWindowDimensions();
  const insets = useSafeAreaInsets();
  const panel = window.width >= DETAIL_PANEL_MIN_WIDTH;
  const reduced = useReducedMotion();
  const progress = useRef(new Animated.Value(0)).current;
  useEffect(() => {
    if (!visible) {
      progress.setValue(0);
      return;
    }
    if (reduced) {
      progress.setValue(1);
      return;
    }
    progress.setValue(0);
    Animated.timing(progress, {
      toValue: 1,
      duration: duration.fast,
      easing: easing.smoothOut,
      useNativeDriver: Platform.OS !== "web",
    }).start();
  }, [visible, reduced, progress]);
  const enter = panel
    ? {
        transform: [
          { scale: progress.interpolate({ inputRange: [0, 1], outputRange: [0.96, 1] }) },
        ],
      }
    : {
        transform: [
          { translateY: progress.interpolate({ inputRange: [0, 1], outputRange: [24, 0] }) },
        ],
      };
  return (
    <Modal visible={visible} transparent animationType="none" onRequestClose={onClose}>
      <ThemeScope>
        <KeyboardAvoidingView behavior={sheetKeyboardBehavior(Platform.OS)} style={{ flex: 1 }}>
          <View className={cx("flex-1", panel ? "items-center justify-center p-6" : undefined)}>
            {/* Animated views take no class names (NativeWind); they carry only the motion. */}
            <Animated.View
              pointerEvents="box-none"
              style={[StyleSheet.absoluteFill, { opacity: progress }]}
            >
              <Pressable
                testID="detail-backdrop"
                accessibilityRole="button"
                accessibilityLabel={closeLabel}
                onPress={onClose}
                className="flex-1 bg-foreground/40"
              />
            </Animated.View>
            <Animated.View
              style={[
                panel
                  ? { width: "100%", maxWidth: DETAIL_PANEL_MAX_WIDTH, height: window.height * 0.9 }
                  : { flex: 1 },
                { opacity: progress },
                enter,
              ]}
            >
              <View
                accessibilityViewIsModal
                aria-modal
                role="dialog"
                aria-label={title}
                className={cx(
                  "flex-1 bg-background",
                  panel ? "overflow-hidden rounded-xl border border-border" : undefined,
                )}
                style={panel ? undefined : { paddingTop: insets.top }}
              >
                <View className="flex-row items-center gap-2 border-b border-border px-4 py-2 md:px-6">
                  <Text variant="heading" numberOfLines={1} className="flex-1">
                    {title}
                  </Text>
                  {actions}
                  <IconButton icon="close" label={closeLabel} tone="muted" onPress={onClose} />
                </View>
                <ScrollView
                  testID="detail-body"
                  className="flex-1"
                  contentContainerClassName="gap-3 px-3 pb-8 pt-3 md:gap-4 md:px-6 md:pt-4"
                  contentContainerStyle={panel ? undefined : { paddingBottom: insets.bottom + 32 }}
                  keyboardShouldPersistTaps="handled"
                >
                  {children}
                </ScrollView>
              </View>
            </Animated.View>
          </View>
        </KeyboardAvoidingView>
      </ThemeScope>
    </Modal>
  );
}
