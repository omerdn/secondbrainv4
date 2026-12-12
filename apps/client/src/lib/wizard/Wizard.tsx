import { Button, Dialog, Text, themes, useBreakpoint, useScheme } from "@secondbrain/ui";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useShortcuts } from "@/lib/shortcuts";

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

/** "Adım 2 / 5 · Alt adımlar" over a bar with one part per step: where the user is (UX11). */
export function WizardProgress({ index, steps }: { index: number; steps: readonly WizardStep[] }) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const step = steps[index];
  return (
    <View style={{ gap: 10 }}>
      <View aria-hidden className="flex-row" style={{ gap: 4 }}>
        {steps.map(({ key }, at) => (
          <View
            key={key}
            style={{
              flex: 1,
              height: 4,
              borderRadius: 2,
              backgroundColor: at <= index ? c.primary : c["surface-2"],
            }}
          />
        ))}
      </View>
      <View className="flex-row items-baseline" style={{ gap: 8 }}>
        {step !== undefined ? (
          <Text weight={700} className="flex-1">
            {step.title}
          </Text>
        ) : null}
        <Text variant="meta" weight={400} tone="muted">
          {t("wizard.progress", { current: index + 1, total: steps.length })}
        </Text>
      </View>
    </View>
  );
}

/**
 * Cancel or back, skip (for optional steps) and next; on the summary, back and the finishing
 * action. No hover; every control is a plain button (ADR-0012).
 */
export function WizardFooter({
  wizard,
  finishLabel,
  onFinish,
  onCancel,
  busy = false,
}: {
  wizard: ReturnType<typeof useWizard>;
  finishLabel: string;
  onFinish: () => void;
  onCancel?: () => void;
  busy?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <View className="flex-row flex-wrap items-center justify-end gap-2">
      {wizard.index > 0 ? (
        <Button title={t("wizard.back")} variant="ghost" onPress={wizard.back} />
      ) : onCancel === undefined ? null : (
        <Button title={t("wizard.cancel")} variant="ghost" onPress={onCancel} />
      )}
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

/** Window widths (design: 600); the summary holds two columns, so it is wider (UX4). */
const STEP_WIDTH = 600;
const SUMMARY_WIDTH = 880;

/**
 * The window a step-by-step creation runs in (design: Yeni görev, Yeni rutin; UX4, UX11): the
 * progress, the step, and a footer with the moves and, on the left, what the caller puts there.
 */
export function WizardWindow({
  visible,
  onClose,
  title,
  subtitle,
  icon,
  steps,
  wizard,
  finishLabel,
  onFinish,
  busy,
  error,
  note,
  children,
}: {
  visible: boolean;
  onClose: () => void;
  title: string;
  subtitle?: string | undefined;
  icon?: ReactNode;
  steps: readonly WizardStep[];
  wizard: ReturnType<typeof useWizard>;
  finishLabel: string;
  onFinish: () => void;
  busy: boolean;
  /** Why saving failed; what was typed stays. */
  error?: string | undefined;
  /** At the left of the footer, e.g. the plan in one line. */
  note?: ReactNode;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const compact = useBreakpoint() === "compact";
  useShortcuts({
    submit: visible && !busy ? (wizard.onSummary ? onFinish : wizard.next) : undefined,
  });
  const moves = (
    <WizardFooter
      wizard={wizard}
      finishLabel={finishLabel}
      busy={busy}
      onFinish={onFinish}
      onCancel={onClose}
    />
  );
  return (
    <Dialog
      visible={visible}
      onClose={onClose}
      title={title}
      {...(subtitle === undefined ? {} : { subtitle })}
      icon={icon}
      closeLabel={t("tags.close")}
      width={wizard.onSummary ? SUMMARY_WIDTH : STEP_WIDTH}
      footer={
        <View
          className={compact ? "flex-1" : "flex-1 flex-row items-center"}
          style={{ gap: compact ? 8 : 12 }}
        >
          <View style={compact ? undefined : { flex: 1, minWidth: 0 }}>{note}</View>
          {moves}
        </View>
      }
    >
      <View style={{ gap: 20 }}>
        <WizardProgress index={wizard.index} steps={steps} />
        {children}
        {error === undefined ? null : (
          <Text tone="danger" accessibilityRole="alert">
            {error}
          </Text>
        )}
      </View>
    </Dialog>
  );
}
