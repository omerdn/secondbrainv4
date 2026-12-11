import { readFileSync } from "node:fs";
import { join } from "node:path";

import { fontFor } from "../src/fonts";
import { motion } from "../src/motion";
import { presetTheme } from "../src/tailwind-preset";
import { contrastRatio, effectVar, parseHex, relativeLuminance, themeCss } from "../src/theme";
import {
  type ColorScheme,
  designColorNames,
  designThemes,
  effects,
  layout,
  radius,
  spacing,
  textStyles,
} from "../src/tokens";

/**
 * T7.8.2: the tokens must equal design language 1.0 (`design/tokens/tokens.css`) value for
 * value, with nothing rounded (ADR-0031). The hand-off file is read as it is.
 */
const css = readFileSync(join(__dirname, "../../../design/tokens/tokens.css"), "utf8");
const [dayBlock = "", rest = ""] = css.split(':root[data-theme="aksam"]');
const eveningBlock = rest.split("@media")[0] ?? "";

function cssVars(block: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [, name, value] of block.matchAll(/--([\w-]+):\s*([^;]+);/g)) {
    if (name !== undefined && value !== undefined) out[name] = value.trim();
  }
  return out;
}

const day = cssVars(dayBlock);
const evening = { ...day, ...cssVars(eveningBlock) };
const source: Record<ColorScheme, Record<string, string>> = { light: day, dark: evening };
const px = (value: string | undefined) => Number.parseFloat(value ?? "NaN");
const lum = (hex: string) => relativeLuminance(parseHex(hex) ?? [0, 0, 0]);

describe("design tokens equal the hand-off package", () => {
  it.each(["light", "dark"] as const)("%s colors", (scheme) => {
    for (const name of designColorNames) {
      expect([name, designThemes[scheme][name].toUpperCase()]).toEqual([
        name,
        source[scheme][name]?.toUpperCase(),
      ]);
    }
  });

  it.each(["light", "dark"] as const)("%s shadows, overlays and focus rings", (scheme) => {
    const resolve = (value: string): string =>
      value
        .replace(/var\(--([\w-]+)\)/g, (_match: string, n: string) => source[scheme][n] ?? n)
        .replace(/\s+/g, " ")
        .toUpperCase();
    for (const [key, value] of Object.entries(effects[scheme]) as [string, string][]) {
      const name = effectVar(key as keyof (typeof effects)["light"]).slice(2);
      const expected = source[scheme][name];
      // Effects drawn only in the component sheet have no `tokens.css` variable.
      if (expected === undefined) continue;
      expect([name, value.replace(/\s+/g, " ").toUpperCase()]).toEqual([
        name,
        expected === undefined ? undefined : resolve(expected),
      ]);
    }
  });

  it("spacing, radii and sizes", () => {
    for (const step of [1, 2, 3, 4, 5, 6, 8, 10, 12, 16] as const) {
      expect([step, spacing[step]]).toEqual([step, px(day[`space-${step}`])]);
    }
    expect(radius.xs).toBe(px(day["radius-xs"]));
    expect(radius.sm).toBe(px(day["radius-sm"]));
    expect(radius.md).toBe(px(day["radius-md"]));
    expect(radius["card-sm"]).toBe(px(day["radius-card-sm"]));
    expect(radius.lg).toBe(px(day["radius-lg"]));
    expect(radius.xl).toBe(px(day["radius-xl"]));
    expect(radius.full).toBe(px(day["radius-full"]));
    expect(layout.controlHeight).toBe(px(day["control-h"]));
    expect(layout.controlHeightDense).toBe(px(day["control-h-dense"]));
    expect(layout.sidebarWidth).toBe(px(day["sidebar-w"]));
    expect(layout.topBarHeight).toBe(px(day["topbar-h"]));
    expect(layout.contentMaxWidth).toBe(px(day["content-max"]));
  });

  it("type scale", () => {
    for (const [name, style] of Object.entries(textStyles)) {
      expect([name, style.size, style.lineHeight]).toEqual([
        name,
        px(day[`text-${name}`]),
        px(day[`leading-${name}`]),
      ]);
      expect(presetTheme.fontSize[name]).toEqual([`${style.size}px`, `${style.lineHeight}px`]);
    }
    expect(textStyles.display.tracking).toBe(px(day["tracking-display"]));
    expect(textStyles.label.tracking).toBe(px(day["tracking-label"]));
  });

  it("motion", () => {
    expect(motion.fast).toBe(px(day["dur-fast"]));
    expect(motion.base).toBe(px(day["dur-base"]));
    expect(motion.page).toBe(px(day["dur-page"]));
  });
});

describe("design colors", () => {
  // Text on its usual ground; disabled text is exempt (WCAG 1.4.3).
  const pairs: [string, string][] = [
    ["ink", "bg"],
    ["ink", "surface"],
    ["ink-2", "surface-2"],
    ["ink-muted", "bg"],
    ["ink-muted", "surface"],
    ["ink-muted", "surface-2"],
    ["ink-subtle", "bg"],
    ["ink-subtle", "surface"],
    ["on-primary", "primary"],
    ["on-primary", "primary-hover"],
    ["primary-ink", "primary-soft"],
    ["primary", "surface"],
    ["amber-ink", "amber-soft"],
    ["danger-ink", "danger-soft"],
    ["danger", "surface"],
    ["type-gorev", "type-gorev-soft"],
    ["type-rutin", "type-rutin-soft"],
    ["type-hedef", "type-hedef-soft"],
    ["type-not", "type-not-soft"],
  ];

  it.each(["light", "dark"] as const)("%s text pairs reach 4.5:1", (scheme) => {
    const t = designThemes[scheme] as Record<string, string>;
    for (const [fg, bg] of pairs) {
      const ratio = contrastRatio(lum(t[fg] ?? ""), lum(t[bg] ?? ""));
      expect({ fg, bg, pass: ratio >= 4.5 }).toEqual({ fg, bg, pass: true });
    }
  });
});

describe("themeCss", () => {
  it("puts Gündüz on :root and Akşam on data-theme=aksam", () => {
    const sheet = themeCss();
    const [root = "", aksam = ""] = sheet.split("\n");
    expect(root.startsWith(":root {")).toBe(true);
    expect(root).toContain("--color-bg: 247 244 238;");
    expect(aksam.startsWith(':root[data-theme="aksam"] {')).toBe(true);
    expect(aksam).toContain("--color-bg: 22 19 15;");
    expect(aksam).toContain("--shadow-card: none;");
    expect(root).toContain("--font-body: Figtree_400Regular,");
  });
});

describe("fontFor", () => {
  it("picks the face of the weight, or the nearest one it has", () => {
    expect(fontFor("body", 600)).toBe("Figtree_600SemiBold");
    expect(fontFor("display", 400)).toBe("BricolageGrotesque_500Medium");
    expect(fontFor("editor", 700)).toBe("Newsreader_600SemiBold");
  });
});
