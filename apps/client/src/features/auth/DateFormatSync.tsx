import { useEffect } from "react";

import { DEFAULT_DATE_FORMAT, setDateFormat } from "@/lib/dates";

import { useSession } from "./session";

/**
 * Keeps the date format in step with the signed-in user's account preference (PRD UX9, T7.7.10),
 * like `LanguageSync` does for the language. Signed out, the default applies. Renders nothing.
 */
export function DateFormatSync() {
  const { state } = useSession();
  const format = state.status === "signedIn" ? state.user.date_format : DEFAULT_DATE_FORMAT;
  useEffect(() => {
    setDateFormat(format);
  }, [format]);
  return null;
}
