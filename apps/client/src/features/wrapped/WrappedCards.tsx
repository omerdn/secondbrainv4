import { useApi } from "@secondbrain/api-client/react";
import type { Wrapped, WrappedPeriod } from "@secondbrain/api-types";
import { Button, Card, Text } from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { APP_NAME } from "@/lib/app-info";
import { type ShareCard, type ShareOutcome, shareCard } from "@/lib/share-image";

import {
  wrappedCard,
  wrappedLines,
  wrappedPeriods,
  wrappedRange,
  wrappedStats,
  wrappedTitle,
} from "./model";

type Share = (card: ShareCard) => Promise<ShareOutcome>;

/** One finished period (OZ2); hidden while loading, on error and for an idle period. */
function WrappedCard({ period, share }: { period: WrappedPeriod; share: Share }) {
  const { t, i18n } = useTranslation();
  const api = useApi();
  const [state, setState] = useState<"idle" | "busy" | "done" | "failed">("idle");
  const query = useQuery({
    queryKey: ["wrapped", period],
    queryFn: () => api.wrapped.get(period),
    // A finished period changes only when the user corrects the past.
    staleTime: 60 * 60 * 1000,
  });
  if (query.data === undefined || query.data.empty) return null;
  const w: Wrapped = query.data;
  const lines = wrappedLines(w, t, false);
  return (
    <Card className="gap-3" testID={`wrapped-${period}`}>
      <View className="gap-1">
        <Text variant="section" weight={600}>
          {wrappedTitle(w, t, i18n.language)}
        </Text>
        <Text tone="muted">{wrappedRange(w, i18n.language)}</Text>
      </View>
      <View className="flex-row flex-wrap gap-3">
        {wrappedStats(w, t).map((stat) => (
          <View key={stat.label} className="min-w-[45%] flex-1 gap-0.5">
            <Text variant="section" weight={700}>
              {stat.value}
            </Text>
            <Text tone="muted">{stat.label}</Text>
          </View>
        ))}
      </View>
      {lines.map((line) => (
        <Text key={line}>{line}</Text>
      ))}
      <Button
        title={t("wrapped.share")}
        variant="secondary"
        loading={state === "busy"}
        onPress={() => {
          setState("busy");
          share(wrappedCard(w, t, i18n.language, APP_NAME)).then(
            (outcome) => {
              setState(outcome === "cancelled" ? "idle" : "done");
            },
            () => {
              setState("failed");
            },
          );
        }}
      />
      {state === "done" ? <Text tone="muted">{t("wrapped.shared")}</Text> : null}
      {state === "failed" ? <Text tone="danger">{t("wrapped.shareFailed")}</Text> : null}
    </Card>
  );
}

/**
 * Wrapped cards on the home screen (OZ2, OZ5): the finished week, month and year, each shown
 * throughout the next period, with an image made on the device to share (OZ6).
 */
export function WrappedCards({ share = shareCard }: { share?: Share }) {
  return (
    <>
      {wrappedPeriods.map((period) => (
        <WrappedCard key={period} period={period} share={share} />
      ))}
    </>
  );
}
