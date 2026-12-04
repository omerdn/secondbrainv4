import { EmptyState } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";

import { useTagFilter } from "./TagFilterProvider";

/** A screen that has items, none of them with the chosen tags (E6). */
export function TagFilterEmpty() {
  const { t } = useTranslation();
  const { clear } = useTagFilter();
  return (
    <EmptyState
      title={t("tagFilter.noMatch")}
      action={{ title: t("tagFilter.clear"), onPress: clear }}
    />
  );
}
