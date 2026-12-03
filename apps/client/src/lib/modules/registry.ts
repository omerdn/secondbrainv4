import type Ionicons from "@expo/vector-icons/Ionicons";
import type { Item } from "@secondbrain/api-types";
import type { TFunction } from "i18next";
import type { ComponentProps, ComponentType } from "react";

/**
 * What an add-on module tells the core app (PRD M1, ARCHITECTURE §13, T6.1.2). Modules live in
 * `features/modules/<name>` and register themselves from `features/modules/index.ts`; the core
 * only reads this registry, so it never imports a module's files.
 */
export interface ClientModule {
  /** The server's module key (`budget`, `subscriptions`). */
  key: string;
  /** Its name in the current language. */
  label: (t: TFunction) => string;
  /** Its own screen; the route file wraps it in `ModuleRoute`. */
  href: string;
  icon: ComponentProps<typeof Ionicons>["name"];
  /** Shown on the home screen while the module is available. */
  HomeWidget?: ComponentType;
  /** Shown inside the item card of the module's items. */
  CardBody?: ComponentType<{ item: Item }>;
}

const modules: ClientModule[] = [];

/** Adds a module; returns a function that removes it again (tests). */
export function registerModule(module: ClientModule): () => void {
  if (modules.some((known) => known.key === module.key)) {
    throw new Error(`module "${module.key}" is registered twice`);
  }
  modules.push(module);
  return () => {
    const at = modules.indexOf(module);
    if (at >= 0) modules.splice(at, 1);
  };
}

/** The registered modules, in registration order. */
export function registeredModules(): readonly ClientModule[] {
  return modules;
}

/** The module an item kind belongs to: `module:budget-entry` → `budget`; built-in kinds have none. */
export function moduleKeyOf(kind: string): string | null {
  if (!kind.startsWith("module:")) return null;
  const name = kind.slice("module:".length);
  return name.split("-")[0] ?? null;
}
