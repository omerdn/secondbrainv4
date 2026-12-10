import { useLocalSearchParams } from "expo-router";

import { SessionScreen } from "@/features/sessions";

export default function Page() {
  const { shared, personal } = useLocalSearchParams<{ shared?: string; personal?: string }>();
  return <SessionScreen sharedId={shared} personal={personal === "1"} />;
}
