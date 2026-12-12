import { useToast } from "@secondbrain/ui";
import { useTranslation } from "react-i18next";

/** Says that something is done and offers "Geri al" for five seconds (design, T7.8.17). */
export function useDoneToast(): (message: string, undo: () => void) => void {
  const { t } = useTranslation();
  const toast = useToast();
  return (message, undo) => {
    toast.show({ message, tone: "success", action: { label: t("tasks.undo"), onPress: undo } });
  };
}
