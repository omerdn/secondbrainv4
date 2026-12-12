import { useLocalSearchParams } from "expo-router";

import { SessionScreen } from "@/features/sessions";

export default function Page() {
  const { shared, personal, item } = useLocalSearchParams<{
    shared?: string;
    personal?: string;
    item?: string;
  }>();
  return <SessionScreen sharedId={shared} personal={personal === "1"} itemId={item} />;
}
