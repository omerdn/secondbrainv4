import { useApi } from "@secondbrain/api-client/react";
import {
  Button,
  EmptyState,
  Icon,
  StatePressable,
  Text,
  themes,
  useScheme,
  webTransition,
} from "@secondbrain/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useWindowDimensions, View } from "react-native";

import { WorkTimeCard } from "@/features/sessions";
import { Screen } from "@/features/shell";
import { useOpenItem } from "@/lib/detail";
import { TagFilterEmpty, useTagFiltered } from "@/lib/tag-filter";

import { type Preset, PRESETS } from "./model";
import { PRESET_LOOK, TrackerCard } from "./TrackerCard";
import { TrackerFormSheet } from "./TrackerFormSheet";

/**
 * The Trackers page (design: Takipler): work time kept by sessions, then the user's own trackers
 * (PRD K1-K5, T5). With none yet, the presets invite the first one.
 */
export function TrackersScreen() {
  const { t } = useTranslation();
  const api = useApi();
  const c = themes[useScheme()];
  const openItem = useOpenItem();
  const wide = useWindowDimensions().width >= 768;
  // `undefined`: closed; `null`: open with no preset chosen yet.
  const [creating, setCreating] = useState<Preset | null | undefined>(undefined);
  const trackers = useQuery({
    queryKey: ["trackers"],
    queryFn: () => api.items.filter({ kinds: ["tracker"] }, { limit: 200 }),
  });
  const shown = useTagFiltered(trackers.data?.items, (item) => item.id);
  const openTracker = (id: string) => {
    openItem("tracker", id);
  };
  const empty = trackers.data !== undefined && trackers.data.items.length === 0;

  const header = (
    <View
      className="flex-row flex-wrap items-center"
      style={{ gap: 16, paddingTop: wide ? 32 : 16 }}
    >
      <View className="shrink">
        <Text variant="page" aria-hidden accessibilityElementsHidden>
          {t("nav.trackers")}
        </Text>
        <Text variant="small" tone="muted">
          {t("trackers.page.subtitle")}
        </Text>
      </View>
      <View style={{ marginLeft: "auto" }}>
        <Button
          title={t("trackers.new")}
          leading={<Icon icon="add" size={18} strokeWidth={2} color={c["on-primary"]} />}
          onPress={() => {
            setCreating(null);
          }}
        />
      </View>
    </View>
  );

  return (
    <Screen title={t("nav.trackers")} width="wide" header={header}>
      <Section title={t("trackers.page.automatic")}>
        <WorkTimeCard />
      </Section>
      <Section title={t("trackers.page.yours")}>
        {trackers.isPending ? (
          <Text tone="muted">{t("common.loading")}</Text>
        ) : trackers.isError ? (
          <EmptyState
            title={t("trackers.loadFailed")}
            action={{
              title: t("items.detail.retry"),
              onPress: () => {
                void trackers.refetch();
              },
            }}
          />
        ) : empty ? (
          <PresetPicker
            onPick={(preset) => {
              setCreating(preset);
            }}
          />
        ) : shown.length === 0 ? (
          <TagFilterEmpty />
        ) : (
          <View className="flex-row flex-wrap" style={{ gap: 16 }}>
            {shown.map((item) => (
              <View
                key={item.id}
                style={{ flexGrow: 1, flexShrink: 1, flexBasis: 360, minWidth: 0 }}
              >
                <TrackerCard
                  item={item}
                  onOpen={() => {
                    openTracker(item.id);
                  }}
                />
              </View>
            ))}
          </View>
        )}
      </Section>
      <TrackerFormSheet
        visible={creating !== undefined}
        {...(creating === null || creating === undefined ? {} : { initialPreset: creating })}
        onClose={() => {
          setCreating(undefined);
        }}
        onCreated={(tracker) => {
          setCreating(undefined);
          openTracker(tracker.item.id);
        }}
      />
    </Screen>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <View style={{ gap: 12 }}>
      <Text variant="eyebrow" tone="muted" role="heading" aria-level={2}>
        {title}
      </Text>
      {children}
    </View>
  );
}

/** "Ne takip etmek istersin?": the presets as tiles; one opens the form with it chosen (K5). */
function PresetPicker({ onPick }: { onPick: (preset: Preset) => void }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  return (
    <View
      className="items-center"
      style={{
        gap: 20,
        padding: 32,
        backgroundColor: c.surface,
        borderWidth: 1,
        borderColor: c.border,
        borderRadius: 20,
      }}
    >
      <View
        aria-hidden
        className="items-center justify-center"
        style={{ width: 56, height: 56, borderRadius: 16, backgroundColor: c["surface-2"] }}
      >
        <Icon icon="tracker" size={24} color={c["ink-muted"]} />
      </View>
      <View className="items-center" style={{ gap: 4, maxWidth: 480 }}>
        <Text variant="section" style={{ textAlign: "center" }}>
          {t("trackers.page.emptyTitle")}
        </Text>
        <Text tone="muted" style={{ textAlign: "center" }}>
          {t("trackers.page.emptyHint")}
        </Text>
      </View>
      <View className="w-full flex-row flex-wrap" style={{ gap: 12 }}>
        {PRESETS.map((preset) => {
          const look = PRESET_LOOK[preset];
          return (
            <StatePressable
              key={preset}
              accessibilityRole="button"
              accessibilityLabel={`${t(`trackers.preset.${preset}`)}: ${t(`trackers.presetHint.${preset}`)}`}
              onPress={() => {
                onPick(preset);
              }}
              style={({ hovered }) => ({
                flexGrow: 1,
                flexShrink: 1,
                flexBasis: 200,
                gap: 8,
                padding: 18,
                backgroundColor: c.surface,
                borderWidth: 1,
                borderColor: hovered ? c["border-strong"] : c.border,
                borderRadius: 14,
                ...webTransition(),
              })}
            >
              <View
                aria-hidden
                className="items-center justify-center"
                style={{ width: 36, height: 36, borderRadius: 10, backgroundColor: c[look.soft] }}
              >
                <Icon icon={look.icon} size={18} color={c[look.color]} />
              </View>
              <Text weight={700}>{t(`trackers.preset.${preset}`)}</Text>
              <Text variant="small" tone="muted">
                {t(`trackers.presetHint.${preset}`)}
              </Text>
            </StatePressable>
          );
        })}
      </View>
    </View>
  );
}
