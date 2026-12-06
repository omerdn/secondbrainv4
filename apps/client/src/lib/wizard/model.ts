/** One step of a step-by-step creation (PRD UX11). */
export interface WizardStep {
  key: string;
  /** Shown above the step and in the progress line. */
  title: string;
  /** May be passed over without filling it in. */
  optional?: boolean;
  /** Whether the step may be left forward; shows its errors when it may not. */
  validate?: () => boolean;
}

/** The index after `index` when going forward; stays put on the last step. */
export function nextIndex(index: number, count: number): number {
  return Math.min(index + 1, count - 1);
}

/** The index before `index` when going back; stays put on the first step. */
export function previousIndex(index: number): number {
  return Math.max(index - 1, 0);
}

/**
 * The first step, up to `last`, whose checks fail; `null` when all pass. The summary uses it to
 * send the user to what is still missing.
 */
export function firstInvalid(steps: readonly WizardStep[], last = steps.length - 1): number | null {
  for (let at = 0; at <= last; at += 1) {
    const step = steps[at];
    if (step?.validate !== undefined && !step.validate()) return at;
  }
  return null;
}
