import { Button, Text } from "@secondbrain/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { nextIndex, previousIndex, type WizardStep } from "./model";

/** Where a step-by-step creation is, and the moves between its steps (PRD UX11). */
export function useWizard(steps: readonly WizardStep[]) {
  const [index, setIndex] = useState(0);
  const count = steps.length;
  const step = steps[Math.min(index, count - 1)];
  const onSummary = index >= count - 1;
  return {
    index,
    step,
    onSummary,
    next: () => {
      if (step?.validate === undefined || step.validate()) {
        setIndex((at) => nextIndex(at, count));
      }
    },
    skip: () => {
      setIndex((at) => nextIndex(at, count));
    },
    back: () => {
      setIndex((at) => previousIndex(at));
    },
    goTo: setIndex,
    reset: () => {
      setIndex(0);
    },
  };
}

/** "Adım 2 / 5 · Alt kırılımlar": where the user is (UX11). */
export function WizardProgress({ index, steps }: { index: number; steps: readonly WizardStep[] }) {
  const { t } = useTranslation();
  const step = steps[index];
  return (
    <View className="gap-1">
      <Text variant="caption" tone="muted">
        {t("wizard.progress", { current: index + 1, total: steps.length })}
      </Text>
      {step !== undefined ? <Text variant="heading">{step.title}</Text> : null}
    </View>
  );
}

/**
 * Back, skip (for optional steps) and next; on the summary, back and the finishing action. No
 * hover; every control is a plain button (ADR-0012).
 */
export function WizardFooter({
  wizard,
  finishLabel,
  onFinish,
  busy = false,
}: {
  wizard: ReturnType<typeof useWizard>;
  finishLabel: string;
  onFinish: () => void;
  busy?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <View className="flex-row flex-wrap items-center justify-end gap-2">
      {wizard.index > 0 ? (
        <Button title={t("wizard.back")} variant="ghost" onPress={wizard.back} />
      ) : null}
      {!wizard.onSummary && wizard.step?.optional === true ? (
        <Button title={t("wizard.skip")} variant="secondary" onPress={wizard.skip} />
      ) : null}
      {wizard.onSummary ? (
        <Button title={finishLabel} loading={busy} disabled={busy} onPress={onFinish} />
      ) : (
        <Button title={t("wizard.next")} onPress={wizard.next} />
      )}
    </View>
  );
}
