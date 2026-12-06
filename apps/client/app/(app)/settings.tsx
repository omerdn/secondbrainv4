import { type Href, Redirect } from "expo-router";

/** Settings are a modal over the app (PRD UX6); old `/settings` links open it over Today. */
export default function SettingsRoute() {
  const href = "/?settings=1" as Href;
  return <Redirect href={href} />;
}
