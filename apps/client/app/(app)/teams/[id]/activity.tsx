import { useLocalSearchParams } from "expo-router";

import { TeamActivityScreen } from "@/features/teams";

export default function Page() {
  const { id } = useLocalSearchParams<{ id: string }>();
  return <TeamActivityScreen key={id} id={id} />;
}
