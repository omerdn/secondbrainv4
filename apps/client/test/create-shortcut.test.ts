// The rule alone: the feature index also pulls in the creation windows.
import { isNewShortcut } from "@/features/create/kinds";

const key = (k: string, extra: Partial<Parameters<typeof isNewShortcut>[0]> = {}) =>
  isNewShortcut({ key: k, metaKey: false, ctrlKey: false, altKey: false, typing: false, ...extra });

describe('"Yeni ekle" shortcut (UX6)', () => {
  it("opens on N outside text fields only", () => {
    expect(key("n")).toBe(true);
    expect(key("N")).toBe(true);
    expect(key("n", { typing: true })).toBe(false);
    expect(key("n", { metaKey: true })).toBe(false);
    expect(key("n", { ctrlKey: true })).toBe(false);
    expect(key("n", { altKey: true })).toBe(false);
    expect(key("m")).toBe(false);
  });
});
