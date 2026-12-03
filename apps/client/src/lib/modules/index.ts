export { ModuleRoute } from "./ModuleRoute";
export { ModuleCardBody, ModuleWidgets } from "./ModuleSlots";
export { ModuleSwitches } from "./ModuleSwitches";
export { type ClientModule, moduleKeyOf, registeredModules, registerModule } from "./registry";
export {
  MODULES_KEY,
  useAvailableModules,
  useModuleAvailable,
  useModuleStates,
  withStates,
} from "./useModules";
