import type { TFunction } from "i18next";

import { SLASH_BLOCKS, type SlashKey, type SlashLabels } from "./slashMenu";

/** The "/" menu's texts in the app's language (the WebView gets them with `collab-start`). */
export function slashLabels(t: TFunction): SlashLabels {
  const keys: SlashKey[] = [...SLASH_BLOCKS, "linkItem"];
  return {
    menu: t("editor.slash.menu"),
    blocks: t("editor.slash.blocks"),
    app: t("editor.slash.app"),
    empty: t("editor.slash.empty"),
    move: t("editor.slash.move"),
    choose: t("editor.slash.choose"),
    dismiss: t("editor.slash.dismiss"),
    items: Object.fromEntries(
      keys.map((key) => [
        key,
        { title: t(`editor.slash.items.${key}.title`), hint: t(`editor.slash.items.${key}.hint`) },
      ]),
    ) as SlashLabels["items"],
  };
}
