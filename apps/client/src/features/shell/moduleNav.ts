import { useTranslation } from "react-i18next";

import { useAvailableModules } from "@/lib/modules";

import type { ModuleDestination } from "./nav";

/** Entries of the add-on modules the caller may use, after the built-in sections (M1). */
export function useModuleDestinations(): ModuleDestination[] {
  const { t } = useTranslation();
  return useAvailableModules().map((module) => ({
    key: `module:${module.key}`,
    href: module.href,
    icon: module.icon,
    label: module.label(t),
  }));
}
