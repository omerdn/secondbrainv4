import { matchShortcut, type ShortcutEvent, step } from "@/lib/shortcuts";

const press = (key: string, extra: Partial<ShortcutEvent> = {}) =>
  matchShortcut({
    key,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    repeat: false,
    typing: false,
    covered: false,
    ...extra,
  });

describe("keyboard shortcuts (T7.8.16, G3a, H7)", () => {
  it("maps the letters", () => {
    expect(["n", "r", "o", "j", "k", "x"].map((key) => press(key))).toEqual([
      "new",
      "routine",
      "session",
      "next",
      "previous",
      "complete",
    ]);
    expect(press("N")).toBe("new");
    expect(press("T", { shiftKey: true })).toBe("theme");
    expect(press("t")).toBeNull();
    expect(press("m")).toBeNull();
  });

  it("leaves letters alone in text fields, under windows and with other keys held", () => {
    for (const key of ["n", "r", "o", "j", "k", "x", "/"]) {
      expect(press(key, { typing: true })).toBeNull();
      expect(press(key, { altKey: true })).toBeNull();
    }
    for (const key of ["n", "r", "o", "j", "x"]) {
      expect(press(key, { covered: true })).toBeNull();
      expect(press(key, { metaKey: true })).toBeNull();
      expect(press(key, { ctrlKey: true })).toBeNull();
      expect(press(key, { shiftKey: true })).toBeNull();
    }
    expect(press("T", { shiftKey: true, typing: true })).toBeNull();
  });

  it("opens the palette with ⌘K and Ctrl+K anywhere, and / outside text", () => {
    expect(press("k", { metaKey: true, typing: true, covered: true })).toBe("search");
    expect(press("K", { ctrlKey: true })).toBe("search");
    expect(press("/")).toBe("search");
    // On some keyboards "/" needs Shift.
    expect(press("/", { shiftKey: true })).toBe("search");
    expect(press("k", { ctrlKey: true, altKey: true })).toBeNull();
  });

  it("sends a window with ⌘↵ while typing in it", () => {
    expect(press("Enter", { metaKey: true, typing: true, covered: true })).toBe("submit");
    expect(press("Enter", { ctrlKey: true })).toBe("submit");
    expect(press("Enter")).toBeNull();
  });

  it("acts once while a key is held, except for walking the list", () => {
    expect(press("x", { repeat: true })).toBeNull();
    expect(press("n", { repeat: true })).toBeNull();
    expect(press("Enter", { metaKey: true, repeat: true })).toBeNull();
    expect(press("j", { repeat: true })).toBe("next");
  });

  it("walks from the ends and stops at them", () => {
    expect(step(3, -1, 1)).toBe(0);
    expect(step(3, -1, -1)).toBe(2);
    expect(step(3, 0, 1)).toBe(1);
    expect(step(3, 2, 1)).toBe(2);
    expect(step(3, 0, -1)).toBe(0);
    expect(step(0, -1, 1)).toBe(-1);
  });
});
