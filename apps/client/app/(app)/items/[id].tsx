import { type Href, Redirect, useLocalSearchParams } from "expo-router";

import { detailHref } from "@/lib/detail";

/** Old detail address: the item now opens as a modal over its screen (UX3, ADR-0028). */
export default function Page() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const href = detailHref({ kind: "item", id }) as Href;
  return <Redirect href={href} />;
}
