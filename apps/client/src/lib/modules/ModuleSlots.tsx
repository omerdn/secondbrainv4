import type { Item } from "@secondbrain/api-types";
import { View } from "react-native";

import { moduleKeyOf } from "./registry";
import { useAvailableModules } from "./useModules";

/** The home screen widgets of the available modules (M1). */
export function ModuleWidgets() {
  const modules = useAvailableModules().filter((module) => module.HomeWidget !== undefined);
  if (modules.length === 0) return null;
  return (
    <View className="gap-3" testID="module-widgets">
      {modules.map(({ key, HomeWidget }) => (HomeWidget ? <HomeWidget key={key} /> : null))}
    </View>
  );
}

/** The module's part of an item card, for items of an available module. */
export function ModuleCardBody({ item }: { item: Item }) {
  const key = moduleKeyOf(item.kind);
  const module = useAvailableModules().find((candidate) => candidate.key === key);
  const Body = module?.CardBody;
  return Body === undefined ? null : <Body item={item} />;
}
