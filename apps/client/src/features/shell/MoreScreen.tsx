import { Card } from "@secondbrain/ui";
import { usePathname } from "expo-router";
import { useTranslation } from "react-i18next";

import { useModuleDestinations } from "./moduleNav";
import { isActive, moreItems, settings } from "./nav";
import { NavItem } from "./NavItem";
import { Screen } from "./Screen";

/** Phones: the destinations that have no bottom tab of their own. */
export function MoreScreen() {
  const pathname = usePathname();
  const { t } = useTranslation();
  const modules = useModuleDestinations();
  const builtIn = moreItems.filter((d) => d.key !== settings.key);
  return (
    <Screen title={t("nav.more")}>
      <Card className="gap-0 py-1">
        {[...builtIn, ...modules, settings].map((d) => (
          <NavItem key={d.key} destination={d} active={isActive(pathname, d.href)} variant="list" />
        ))}
      </Card>
    </Screen>
  );
}
