import { Icon, StatePressable, Text, themes, useScheme, webTransition } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { Modal, useWindowDimensions, View } from "react-native";
import Svg, { Circle } from "react-native-svg";

/** Focus mode is always drawn dark (design: Çalışma oturumu · Odak modu). */
const c = themes.dark;

/** The clock inside a ring that empties as a countdown runs; a full quiet ring when counting up. */
export function ClockRing({
  size,
  share,
  dark = false,
  children,
}: {
  size: number;
  /** Elapsed share of a countdown, 0..1; `null` counts up. */
  share: number | null;
  dark?: boolean;
  children: React.ReactNode;
}) {
  const scheme = useScheme();
  const colors = dark ? c : themes[scheme];
  const stroke = Math.max(6, Math.round(size / 40));
  const r = (size - stroke) / 2;
  const length = 2 * Math.PI * r;
  const left = share === null ? 1 : 1 - Math.min(1, Math.max(0, share));
  return (
    <View style={{ width: size, height: size }} className="items-center justify-center">
      <View aria-hidden style={{ position: "absolute", inset: 0 }}>
        <Svg width={size} height={size} viewBox={`0 0 ${String(size)} ${String(size)}`}>
          <Circle
            cx={size / 2}
            cy={size / 2}
            r={r}
            fill="none"
            stroke={dark ? colors.border : colors["surface-sunken"]}
            strokeWidth={stroke}
          />
          {share === null || left <= 0 ? null : (
            <Circle
              cx={size / 2}
              cy={size / 2}
              r={r}
              fill="none"
              stroke={colors.primary}
              strokeWidth={stroke}
              strokeLinecap="round"
              strokeDasharray={`${String(left * length)} ${String(length)}`}
              transform={`rotate(-90 ${String(size / 2)} ${String(size / 2)})`}
            />
          )}
        </Svg>
      </View>
      {children}
    </View>
  );
}

/**
 * The running slice full screen and dark, with nothing else on it (design: Odak modu). Pausing,
 * resuming and stopping send the same commands as the session screen (W1, W2); minimising only
 * hides this view, the session keeps going.
 */
export function FocusMode({
  visible,
  clock,
  share,
  caption,
  item,
  running,
  canResume,
  busy,
  onPause,
  onResume,
  onStop,
  onMinimise,
}: {
  visible: boolean;
  clock: string;
  share: number | null;
  caption: string;
  item: string | null;
  running: boolean;
  canResume: boolean;
  busy: boolean;
  onPause: () => void;
  onResume: () => void;
  onStop: () => void;
  onMinimise: () => void;
}) {
  const { t } = useTranslation();
  const { width, height } = useWindowDimensions();
  const ring = Math.min(380, width - 48, height - 340);
  return (
    <Modal visible={visible} animationType="fade" onRequestClose={onMinimise}>
      <View
        accessibilityViewIsModal
        style={{ flex: 1, backgroundColor: c.bg, paddingHorizontal: 24, paddingVertical: 20 }}
      >
        <View className="flex-row items-center" style={{ gap: 12 }}>
          <View
            className="rounded-full"
            style={{
              backgroundColor: c["primary-soft"],
              paddingHorizontal: 12,
              paddingVertical: 6,
            }}
          >
            <Text variant="meta" weight={600} tone="inherit" style={{ color: c["primary-ink"] }}>
              {t("sessions.focus.title")}
            </Text>
          </View>
          <StatePressable
            accessibilityRole="button"
            accessibilityLabel={t("sessions.focus.minimise")}
            onPress={onMinimise}
            className="items-center justify-center"
            style={({ hovered }) => ({
              marginLeft: "auto",
              width: 44,
              height: 44,
              borderRadius: 12,
              backgroundColor: hovered ? c["surface-2"] : "transparent",
              ...webTransition(),
            })}
          >
            <Icon icon="minimize" size={20} color={c["ink-muted"]} />
          </StatePressable>
        </View>
        <View className="flex-1 items-center justify-center" style={{ gap: 28 }}>
          <View className="items-center" style={{ gap: 4 }}>
            <Text tone="inherit" style={{ color: c["ink-muted"] }}>
              {t("sessions.focus.on")}
            </Text>
            <Text
              weight={700}
              tone="inherit"
              style={{ color: c.ink, fontSize: 18, lineHeight: 24 }}
            >
              {item ?? t("sessions.noItem")}
            </Text>
          </View>
          <ClockRing size={Math.max(200, ring)} share={share} dark>
            <Text
              accessibilityRole="timer"
              accessibilityLabel={t("sessions.clock")}
              tone="inherit"
              numeric
              style={{
                color: c.ink,
                fontSize: Math.max(48, Math.round(Math.max(200, ring) / 4)),
                lineHeight: Math.max(56, Math.round(Math.max(200, ring) / 3.4)),
                fontWeight: "600",
              }}
            >
              {clock}
            </Text>
            <Text tone="inherit" style={{ color: c["ink-muted"] }}>
              {caption}
            </Text>
          </ClockRing>
          <View className="flex-row items-center" style={{ gap: 12 }}>
            <StatePressable
              accessibilityRole="button"
              accessibilityLabel={running ? t("sessions.pause") : t("sessions.resume")}
              disabled={busy || (!running && !canResume)}
              onPress={running ? onPause : onResume}
              className="flex-row items-center"
              style={({ hovered }) => ({
                height: 56,
                gap: 10,
                paddingHorizontal: 32,
                borderRadius: 16,
                backgroundColor: c.primary,
                opacity: hovered ? 0.9 : 1,
                ...webTransition(),
              })}
            >
              <Icon icon={running ? "pause" : "resume"} size={20} color={c["on-primary"]} />
              <Text weight={700} tone="inherit" style={{ color: c["on-primary"], fontSize: 16 }}>
                {running ? t("sessions.pause") : t("sessions.resume")}
              </Text>
            </StatePressable>
            <StatePressable
              accessibilityRole="button"
              accessibilityLabel={t("sessions.focus.stop")}
              disabled={busy}
              onPress={onStop}
              style={({ hovered }) => ({
                height: 52,
                justifyContent: "center",
                paddingHorizontal: 20,
                borderRadius: 14,
                backgroundColor: hovered ? c["surface-2"] : "transparent",
                ...webTransition(),
              })}
            >
              <Text weight={600} tone="inherit" style={{ color: c["ink-muted"], fontSize: 16 }}>
                {t("sessions.focus.stop")}
              </Text>
            </StatePressable>
          </View>
        </View>
      </View>
    </Modal>
  );
}
