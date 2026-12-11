import { BricolageGrotesque_500Medium } from "@expo-google-fonts/bricolage-grotesque/500Medium";
import { BricolageGrotesque_600SemiBold } from "@expo-google-fonts/bricolage-grotesque/600SemiBold";
import { BricolageGrotesque_700Bold } from "@expo-google-fonts/bricolage-grotesque/700Bold";
import { Figtree_400Regular } from "@expo-google-fonts/figtree/400Regular";
import { Figtree_500Medium } from "@expo-google-fonts/figtree/500Medium";
import { Figtree_600SemiBold } from "@expo-google-fonts/figtree/600SemiBold";
import { Figtree_700Bold } from "@expo-google-fonts/figtree/700Bold";
import { Newsreader_400Regular } from "@expo-google-fonts/newsreader/400Regular";
import { Newsreader_500Medium } from "@expo-google-fonts/newsreader/500Medium";
import { Newsreader_600SemiBold } from "@expo-google-fonts/newsreader/600SemiBold";
import { useFonts } from "expo-font";
import { Platform } from "react-native";

import { fontFallbacks, fontFaces, type FontRole } from "./tokens";

/**
 * The design faces, bundled with the app (ADR-0031): no request goes to Google's servers.
 * Each weight is its own family, named as in {@link fontFaces}; only the weights the design
 * uses are imported, so the others stay out of the bundle.
 */
export const fontAssets = {
  BricolageGrotesque_500Medium,
  BricolageGrotesque_600SemiBold,
  BricolageGrotesque_700Bold,
  Figtree_400Regular,
  Figtree_500Medium,
  Figtree_600SemiBold,
  Figtree_700Bold,
  Newsreader_400Regular,
  Newsreader_500Medium,
  Newsreader_600SemiBold,
} as const satisfies Record<string, unknown>;

/**
 * `fontFamily` for a face at a weight; a missing weight takes the nearest one the face has.
 * On the web the fallbacks follow, so text shows in the system font until the face arrives.
 */
export function fontFor(role: FontRole, weight: number): string {
  const faces = fontFaces[role] as Record<number, string>;
  const weights = Object.keys(faces).map(Number);
  const nearest = weights.reduce((best, w) =>
    Math.abs(w - weight) < Math.abs(best - weight) ? w : best,
  );
  const family = faces[nearest] ?? "";
  return Platform.OS === "web" ? `${family}, ${fontFallbacks[role]}` : family;
}

/**
 * Loads the design faces. True once they are ready, or failed (the system font then stands
 * in). Native screens wait for it; the web paints at once and swaps the face in.
 */
export function useDesignFonts(): boolean {
  const [loaded, error] = useFonts(fontAssets);
  return loaded || error !== null;
}
