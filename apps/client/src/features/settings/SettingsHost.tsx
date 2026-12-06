import { DetailModal } from "@secondbrain/ui";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import { type ScreenFrame, ScreenFrameContext } from "@/features/shell";
import { useSettingsModal } from "@/lib/settings";

import { SettingsScreen } from "./SettingsScreen";

const noop = () => undefined;

/**
 * The settings modal of the shell (PRD UX6): centered on wide screens, full screen on phones.
 * It follows `?settings` in the address, like item details follow `?detail`.
 */
export function SettingsHost() {
  const { t } = useTranslation();
  const { isOpen, close } = useSettingsModal();
  const frame = useMemo<ScreenFrame>(() => ({ mode: "modal", setTitle: noop, setItem: noop }), []);
  return (
    <DetailModal
      visible={isOpen}
      onClose={close}
      title={t("nav.settings")}
      closeLabel={t("tags.close")}
    >
      {isOpen ? (
        <ScreenFrameContext.Provider value={frame}>
          <SettingsScreen />
        </ScreenFrameContext.Provider>
      ) : null}
    </DetailModal>
  );
}
