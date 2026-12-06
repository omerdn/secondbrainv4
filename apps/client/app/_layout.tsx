import "../global.css";

import { ApiProvider } from "@secondbrain/api-client/react";
import { ToastProvider, useScheme } from "@secondbrain/ui";
import { Stack } from "expo-router";
import type { ReactNode } from "react";
import { StatusBar } from "expo-status-bar";
import { I18nextProvider } from "react-i18next";
import { GestureHandlerRootView } from "react-native-gesture-handler";
import { SafeAreaProvider } from "react-native-safe-area-context";

import { ConnectivityGate, ConnectivityProvider, useOnConnected } from "@/connectivity";
import { AppTheme } from "@/features/appearance";
import { DateFormatSync, LanguageSync, SessionProvider, useSession } from "@/features/auth";
// Registers the add-on modules with the core (M1, T6.1.2).
import "@/features/modules";
import { api, idempotencyKey, queryClient } from "@/lib/api";
import { UpdateRequired } from "@/lib/client-version";
import { DesktopNotifications } from "@/features/notifications";
import { DesktopDeepLinks } from "@/lib/desktop-links";
import { DesktopUpdater } from "@/lib/desktop-update";
import { i18n } from "@/lib/i18n";

/**
 * A session restore that failed for lack of connection is retried when the connection comes
 * up (only then, so a server answering 5xx is not retried in a loop).
 */
function SessionRecovery() {
  const { state, retry } = useSession();
  useOnConnected(() => {
    if (state.status === "unavailable") retry();
  });
  return null;
}

/** Connection state machine (T0.5.3); the session decides between `/ws` and the probe. */
function Connectivity({ children }: { children: ReactNode }) {
  const { state, forget } = useSession();
  return (
    <ConnectivityProvider
      userId={state.status === "signedIn" ? state.user.id : null}
      // Signed out elsewhere (or the session expired): back to the login screen (T0.5.7).
      onSessionEnded={() => void forget()}
    >
      <SessionRecovery />
      {children}
    </ConnectivityProvider>
  );
}

function ThemedStatusBar() {
  return <StatusBar style={useScheme() === "dark" ? "light" : "dark"} />;
}

/** Root layout: API + query client, session (T0.4.5), connectivity (T0.5.3) and its screens (T0.5.4), i18n (T0.4.7), theme (ADR-0017) chosen in Settings (T7.6.16), desktop self-update (T4.1.4) and deep links (T4.1.5) and notifications (T4.1.2), minimum version (T4.2.7), one stack for every platform (ADR-0012). */
export default function RootLayout() {
  return (
    <GestureHandlerRootView style={{ flex: 1 }}>
      <SafeAreaProvider>
        <I18nextProvider i18n={i18n}>
          <ApiProvider api={api} queryClient={queryClient} idempotencyKey={idempotencyKey}>
            <SessionProvider>
              <LanguageSync />
              <DateFormatSync />
              <Connectivity>
                <AppTheme>
                  <ToastProvider>
                    <ThemedStatusBar />
                    <ConnectivityGate>
                      <Stack screenOptions={{ headerShown: false }} />
                    </ConnectivityGate>
                    <DesktopUpdater />
                    <DesktopDeepLinks />
                    <DesktopNotifications />
                    <UpdateRequired />
                  </ToastProvider>
                </AppTheme>
              </Connectivity>
            </SessionProvider>
          </ApiProvider>
        </I18nextProvider>
      </SafeAreaProvider>
    </GestureHandlerRootView>
  );
}
