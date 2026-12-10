import { useApi } from "@secondbrain/api-client/react";
import type { LinkedTracker, TrackerAmount } from "@secondbrain/api-types";
import { Button, Input, Sheet, Text } from "@secondbrain/ui";
import { useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { normalizeDecimal } from "@/lib/decimal";

interface Prompt {
  date: string;
  trackers: LinkedTracker[];
}

/** The amounts typed per tracker; empty ones are skipped, a bad one is reported. */
export function amountsOf(
  trackers: readonly LinkedTracker[],
  typed: Readonly<Record<string, string>>,
): { entries: TrackerAmount[]; invalid: string[] } {
  const entries: TrackerAmount[] = [];
  const invalid: string[] = [];
  for (const tracker of trackers) {
    const raw = (typed[tracker.item.id] ?? "").trim();
    if (raw === "") {
      continue;
    }
    const value = normalizeDecimal(raw);
    if (value === null) {
      invalid.push(tracker.item.id);
    } else {
      entries.push({ tracker_id: tracker.item.id, value });
    }
  }
  return { entries, invalid };
}

function AmountsSheet({
  prompt,
  onClose,
  onSubmit,
}: {
  prompt: Prompt | null;
  onClose: () => void;
  onSubmit: (entries: TrackerAmount[]) => void;
}) {
  const { t } = useTranslation();
  const [typed, setTyped] = useState<Record<string, string>>({});
  const [invalid, setInvalid] = useState<string[]>([]);
  const trackers = prompt?.trackers ?? [];
  const valueOf = (tracker: LinkedTracker) => typed[tracker.item.id] ?? tracker.last_value ?? "";
  const save = () => {
    const filled = Object.fromEntries(trackers.map((tr) => [tr.item.id, valueOf(tr)]));
    const result = amountsOf(trackers, filled);
    setInvalid(result.invalid);
    if (result.invalid.length === 0) {
      setTyped({});
      onSubmit(result.entries);
    }
  };
  return (
    <Sheet
      visible={prompt !== null}
      onClose={onClose}
      title={t("routines.amounts.title")}
      closeLabel={t("tags.close")}
      footer={
        <View className="flex-row justify-end gap-2">
          <Button
            title={t("routines.amounts.skip")}
            variant="secondary"
            onPress={() => {
              setTyped({});
              setInvalid([]);
              onSubmit([]);
            }}
          />
          <Button title={t("routines.amounts.save")} onPress={save} />
        </View>
      }
    >
      <View className="gap-3">
        <Text tone="muted">{t("routines.amounts.hint")}</Text>
        {trackers.map((tracker) => (
          <Input
            key={tracker.item.id}
            label={t("routines.amounts.field", { title: tracker.item.title, unit: tracker.unit })}
            value={valueOf(tracker)}
            keyboardType="decimal-pad"
            error={invalid.includes(tracker.item.id) ? t("routines.amounts.invalid") : undefined}
            onChangeText={(value) => {
              setTyped((current) => ({ ...current, [tracker.item.id]: value }));
            }}
          />
        ))}
      </View>
    </Sheet>
  );
}

/**
 * Completing a routine linked to trackers (PRD R14): the person is asked for an amount for each
 * tracker, their latest value filled in, or skips with "Kaydetme". Without linked trackers it
 * completes at once.
 */
export function useTrackerAmounts(
  routineId: string,
  complete: (date: string, entries?: TrackerAmount[]) => void,
): { start: (date: string) => void; sheet: ReactNode } {
  const api = useApi();
  const client = useQueryClient();
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const start = (date: string) => {
    void client
      .fetchQuery({
        queryKey: ["routine", routineId, "trackers"],
        queryFn: () => api.routines.trackers(routineId),
        staleTime: 30_000,
      })
      .catch((): LinkedTracker[] => [])
      .then((trackers) => {
        if (trackers.length === 0) {
          complete(date);
        } else {
          setPrompt({ date, trackers });
        }
      });
  };
  const sheet = (
    <AmountsSheet
      prompt={prompt}
      onClose={() => {
        setPrompt(null);
      }}
      onSubmit={(entries) => {
        if (prompt !== null) {
          complete(prompt.date, entries.length === 0 ? undefined : entries);
        }
        setPrompt(null);
      }}
    />
  );
  return { start, sheet };
}
