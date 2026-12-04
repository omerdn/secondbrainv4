import { useLocalSearchParams } from "expo-router";

import { PageRoute } from "@/features/notebooks";

export default function Page() {
  const { id } = useLocalSearchParams<{ id: string }>();
  return <PageRoute key={id} id={id} />;
}
