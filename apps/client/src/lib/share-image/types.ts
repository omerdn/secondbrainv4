/** A Wrapped-style card to turn into a picture (OZ6: made on the device, never uploaded). */
export interface ShareCard {
  title: string;
  subtitle: string;
  stats: { label: string; value: string }[];
  lines: string[];
  footer: string;
  /** File name without extension. */
  name: string;
}

/** How the card left the device: the share sheet, a downloaded file, or not at all. */
export type ShareOutcome = "shared" | "downloaded" | "cancelled";
