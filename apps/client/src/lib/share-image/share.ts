import { Share } from "react-native";

import type { ShareCard, ShareOutcome } from "./types";

/** Native builds share the card as text through the OS share sheet. */
export async function shareCard(card: ShareCard): Promise<ShareOutcome> {
  const message = [
    card.title,
    card.subtitle,
    "",
    ...card.stats.map((s) => `${s.label}: ${s.value}`),
    ...(card.lines.length > 0 ? ["", ...card.lines] : []),
    "",
    card.footer,
  ].join("\n");
  const result = await Share.share({ message, title: card.title });
  return result.action === Share.dismissedAction ? "cancelled" : "shared";
}
