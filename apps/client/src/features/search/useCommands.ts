import { useScheme } from "@secondbrain/ui";
import { type Href, useRouter } from "expo-router";
import { useTranslation } from "react-i18next";

import { useThemePreference } from "@/features/appearance";
import { useCreate } from "@/features/create";
import { destinations, settings } from "@/features/shell";

import { useSettingsModal } from "@/lib/settings";

import type { Command } from "./commands";

/** The palette's commands: create, start working, change the theme, go to a screen. */
export function useCommands(): { commands: Command[]; run: (id: string) => void } {
  const { t } = useTranslation();
  const router = useRouter();
  const create = useCreate();
  const scheme = useScheme();
  const settingsModal = useSettingsModal();
  const [, chooseTheme] = useThemePreference();
  const go = (path: string) => () => {
    const href = path as Href;
    router.push(href);
  };
  const commands: Command[] = [
    {
      id: "task",
      label: t("palette.newTask"),
      icon: "task",
      keys: "N",
      suggested: true,
      run: () => {
        create.open("task");
      },
    },
    {
      id: "routine",
      label: t("palette.newRoutine"),
      icon: "routine",
      keys: "R",
      suggested: true,
      run: () => {
        create.open("routine");
      },
    },
    {
      id: "goal",
      label: t("palette.newGoal"),
      icon: "goal",
      suggested: true,
      run: () => {
        create.open("goal");
      },
    },
    {
      id: "session",
      label: t("palette.session"),
      icon: "session",
      keys: "O",
      suggested: true,
      run: go("/session?personal=1"),
    },
    {
      id: "theme",
      label: t(scheme === "dark" ? "palette.toDay" : "palette.toEvening"),
      icon: scheme === "dark" ? "today" : "theme",
      keys: "⇧T",
      suggested: true,
      run: () => {
        chooseTheme(scheme === "dark" ? "light" : "dark");
      },
    },
    ...[...destinations, settings].map((destination) => ({
      id: `go:${destination.key}`,
      label: t("palette.goTo", { name: t(`nav.${destination.key}`) }),
      icon: destination.icon,
      suggested: false,
      run: destination.key === "settings" ? settingsModal.open : go(destination.href),
    })),
  ];
  return {
    commands,
    run: (id) => {
      commands.find((command) => command.id === id)?.run();
    },
  };
}
