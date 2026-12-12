import { type DesignColorName, Icon, type IconMeaning, themes, useScheme } from "@secondbrain/ui";
import { View } from "react-native";

/** How an item kind looks everywhere: its icon and its two colors (design: `--type-*`). */
export interface KindLook {
  icon: IconMeaning;
  bg: DesignColorName;
  fg: DesignColorName;
}

const looks: Record<string, KindLook> = {
  task: { icon: "task", bg: "type-gorev-soft", fg: "type-gorev" },
  routine: { icon: "routine", bg: "type-rutin-soft", fg: "type-rutin" },
  goal: { icon: "goal", bg: "type-hedef-soft", fg: "type-hedef" },
  page: { icon: "page", bg: "type-not-soft", fg: "type-not" },
  notebook: { icon: "notebook", bg: "type-not-soft", fg: "type-not" },
  tracker: { icon: "tracker", bg: "primary-soft", fg: "primary-ink" },
};
const moduleLook: KindLook = { icon: "module", bg: "surface-2", fg: "ink-muted" };

/** The look of a kind; every `module:<name>` shares one. */
export const kindLook = (kind: string): KindLook => looks[kind] ?? moduleLook;

/** The kind's tile (design: 40 px with 12 px corners, in the kind's soft color). */
export function KindTile({ kind, size = 40 }: { kind: string; size?: number }) {
  const c = themes[useScheme()];
  const look = kindLook(kind);
  return (
    <View
      aria-hidden
      className="items-center justify-center"
      style={{
        width: size,
        height: size,
        borderRadius: size >= 40 ? 12 : size >= 36 ? 10 : 9,
        backgroundColor: c[look.bg],
      }}
    >
      <Icon icon={look.icon} size={size >= 36 ? 18 : 16} color={c[look.fg]} />
    </View>
  );
}
