import { Redirect } from "expo-router";

/** The statistics now sit beside the session (T7.6.14); old links land there. */
export default function Page() {
  return <Redirect href="/session" />;
}
