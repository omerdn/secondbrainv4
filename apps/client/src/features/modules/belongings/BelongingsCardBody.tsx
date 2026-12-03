import type { Item } from "@secondbrain/api-types";
import { Text } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";

/** Where a thing is, inside its item card (M3). */
export function BelongingsCardBody({ item }: { item: Item }) {
  const { t } = useTranslation();
  if (item.description === null || item.description === "") return null;
  return (
    <Text variant="label" tone="muted" className="font-normal">
      {t("belongings.at", { place: item.description })}
    </Text>
  );
}
