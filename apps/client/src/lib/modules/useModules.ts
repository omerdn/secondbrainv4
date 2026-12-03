import { useApi } from "@secondbrain/api-client/react";
import type { ModuleState } from "@secondbrain/api-types";
import { useQuery } from "@tanstack/react-query";

import { type ClientModule, registeredModules } from "./registry";

/** Query key of the caller's module switches; team lists add the team id. */
export const MODULES_KEY = ["modules"] as const;

/** The caller's module switches; nothing is asked while no module is registered. */
export function useModuleStates() {
  const api = useApi();
  return useQuery({
    queryKey: MODULES_KEY,
    queryFn: () => api.modules.list(),
    enabled: registeredModules().length > 0,
  });
}

/** Registered modules paired with the server's state; modules the server does not offer drop. */
export function withStates(
  states: readonly ModuleState[] | undefined,
): { module: ClientModule; state: ModuleState }[] {
  return registeredModules().flatMap((module) => {
    const state = states?.find((candidate) => candidate.key === module.key);
    return state === undefined ? [] : [{ module, state }];
  });
}

/** The modules the caller may use now: on for them or for one of their teams (M1). */
export function useAvailableModules(): readonly ClientModule[] {
  const states = useModuleStates();
  return withStates(states.data)
    .filter(({ state }) => state.available)
    .map(({ module }) => module);
}

/** Whether the module `key` is available; `null` while unknown. */
export function useModuleAvailable(key: string): boolean | null {
  const states = useModuleStates();
  if (states.isPending && registeredModules().length > 0) return null;
  return withStates(states.data).some(({ module, state }) => module.key === key && state.available);
}
