import { Icon, StatePressable, themes, useScheme, webTransition } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";
import { View } from "react-native";

import { useCompleteTask } from "./useCompleteTask";

/**
 * The circle in front of a task (PRD G3a): completes the whole task, with "Geri al" for five
 * seconds. A finished task is only shown as such; its subtasks are opened again one by one.
 */
export function TaskRing({
  id,
  title,
  done,
  late,
  size = 20,
}: {
  id: string;
  title: string;
  done: boolean;
  late: boolean;
  size?: number;
}) {
  const { t } = useTranslation();
  const c = themes[useScheme()];
  const { complete, completing, busy } = useCompleteTask();
  const filled = done || completing;
  return (
    <StatePressable
      accessibilityRole="checkbox"
      accessibilityLabel={t("tasks.completeOf", { title })}
      aria-checked={done}
      aria-disabled={done || busy}
      disabled={done || busy}
      onPress={() => {
        complete(id);
      }}
      className="items-center justify-center"
      style={{ width: 44, height: 44, borderRadius: 22 }}
    >
      {({ hovered }) => (
        <View
          className="items-center justify-center"
          style={{
            width: size,
            height: size,
            borderRadius: size / 2,
            borderWidth: 2,
            borderColor: filled || hovered ? c.primary : late ? c.danger : c["ink-disabled"],
            backgroundColor: filled ? c.primary : hovered ? c["primary-soft"] : "transparent",
            ...webTransition(),
          }}
        >
          {filled ? (
            <Icon icon="confirm" size={size - 8} strokeWidth={3} color={c["on-primary"]} />
          ) : null}
        </View>
      )}
    </StatePressable>
  );
}
