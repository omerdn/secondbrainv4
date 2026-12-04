import { useApi } from "@secondbrain/api-client/react";
import { Button, Card, Text } from "@secondbrain/ui";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Href, useRouter } from "expo-router";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useServerEvent } from "@/connectivity";
import { APP_NAME } from "@/lib/app-info";
import { type DesktopNotifier, desktopNotifier } from "@/lib/desktop-notifications";

import { notificationKind, notificationPath, notificationText } from "./content";
import { NOTIFICATIONS_KEY } from "./useUnreadCount";

/** Realtime event announcing a new notification of the center (T2.8.1). */
const NEW_EVENT = "notification.new";
const PREFERENCES_KEY = [...NOTIFICATIONS_KEY, "preferences"] as const;
const PERMISSION_KEY = [...NOTIFICATIONS_KEY, "desktop-permission"] as const;

function idOf(data: unknown): string | null {
  if (typeof data !== "object" || data === null || !("id" in data)) return null;
  return typeof data.id === "string" ? data.id : null;
}

/**
 * Shows new notifications as OS notifications in the desktop shell (T4.1.2) while the window
 * is in the background, for the types whose channels include push (BL3). A click opens the
 * notification's screen. Renders nothing; does nothing outside the desktop shell.
 */
export function DesktopNotifications({
  notifier = desktopNotifier,
}: {
  notifier?: DesktopNotifier | null;
}) {
  const api = useApi();
  const client = useQueryClient();
  const router = useRouter();
  const { t, i18n } = useTranslation();

  useEffect(() => {
    if (notifier === null) return;
    return notifier.onOpen((path) => {
      // Assigned first: CI has no generated typed routes, where Href is plain string.
      const href = path as Href;
      router.push(href);
    });
  }, [notifier, router]);

  useServerEvent(NEW_EVENT, (data) => {
    const id = idOf(data);
    if (notifier === null || id === null || notifier.inFront()) return;
    void (async () => {
      const [list, preferences] = await Promise.all([
        api.notifications.list(),
        client.fetchQuery({
          queryKey: PREFERENCES_KEY,
          queryFn: () => api.notifications.preferences(),
        }),
      ]);
      const notification = list.notifications.find((n) => n.id === id);
      if (notification === undefined) return;
      const kind = notificationKind(notification.payload);
      const preference = preferences.find((p) => p.kind === kind);
      if (!preference?.channels.includes("push")) return;
      let permission = await notifier.permission();
      if (permission === "default") permission = await notifier.requestPermission();
      client.setQueryData(PERMISSION_KEY, permission);
      if (permission !== "granted") return;
      notifier.show({
        title: APP_NAME,
        body: notificationText(notification.payload, t, i18n.language),
        path: notificationPath(notification.payload) ?? "/notifications",
      });
    })().catch(() => undefined);
  });
  return null;
}

/** The OS permission for desktop notifications, with a button to ask for it (T4.1.2). */
export function DesktopNotificationsCard({
  notifier = desktopNotifier,
}: {
  notifier?: DesktopNotifier | null;
}) {
  const { t } = useTranslation();
  const client = useQueryClient();
  const permission = useQuery({
    queryKey: PERMISSION_KEY,
    queryFn: () => notifier?.permission() ?? Promise.resolve("denied" as const),
    enabled: notifier !== null,
  });
  if (notifier === null || permission.data === undefined) return null;
  const current = permission.data;
  return (
    <Card className="gap-3">
      <View className="gap-1">
        <Text>{t("notifications.desktop.title")}</Text>
        <Text tone="muted">
          {current === "granted"
            ? t("notifications.desktop.granted")
            : current === "denied"
              ? t("notifications.desktop.denied")
              : t("notifications.desktop.default")}
        </Text>
      </View>
      {current === "default" ? (
        <Button
          title={t("notifications.desktop.allow")}
          onPress={() => {
            void notifier.requestPermission().then((next) => {
              client.setQueryData(PERMISSION_KEY, next);
            });
          }}
        />
      ) : null}
    </Card>
  );
}
