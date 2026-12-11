import { act, fireEvent, render, screen } from "@testing-library/react-native";

import { Icon, ICON_HINT_MS, IconButton, icons } from "../src";

describe("icon dictionary (UX1, ADR-0031)", () => {
  it("draws every meaning as valid line art on the 24 grid, or a short letter", () => {
    for (const [meaning, glyph] of Object.entries(icons)) {
      if (glyph.kind === "path") {
        // Only path commands and numbers; every coordinate stays on the grid.
        expect([meaning, /^[MmLlHhVvCcSsQqAaZz0-9.\s,-]*$/.test(glyph.d)]).toEqual([meaning, true]);
        expect([meaning, glyph.d.length > 0 || (glyph.dots?.length ?? 0) > 0]).toEqual([
          meaning,
          true,
        ]);
        for (const [cx, cy] of glyph.dots ?? []) {
          expect(cx).toBeGreaterThanOrEqual(0);
          expect(cy).toBeLessThanOrEqual(24);
        }
      } else {
        expect(glyph.text.length).toBeGreaterThan(0);
        expect(glyph.text.length).toBeLessThanOrEqual(2);
      }
    }
  });

  it("keeps the shared metaphors fixed", () => {
    expect(icons.delete).toEqual(icons.trash);
    expect(icons.members).toEqual(icons.teams);
    expect(icons.add).toEqual({ kind: "path", d: "M12 5v14M5 12h14" });
    expect(icons.more).toMatchObject({ kind: "path", dots: expect.any(Array) as unknown });
    expect(icons.bold).toMatchObject({ kind: "text", text: "B" });
    expect(icons.italic).toMatchObject({ kind: "text", text: "I" });
  });

  it("draws a meaning as an svg hidden from screen readers", async () => {
    await render(<Icon icon="today" />);
    expect(screen.getByTestId("icon-today", { includeHiddenElements: true })).toBeTruthy();
  });
});

describe("IconButton", () => {
  it("is a button named by its label", async () => {
    const onPress = jest.fn();
    await render(<IconButton icon="delete" label="Sil" onPress={onPress} />);
    await fireEvent.press(screen.getByRole("button", { name: "Sil" }));
    expect(onPress).toHaveBeenCalledTimes(1);
  });

  it("blocks presses when disabled or loading", async () => {
    const onPress = jest.fn();
    await render(
      <>
        <IconButton icon="add" label="Ekle" disabled onPress={onPress} />
        <IconButton icon="retry" label="Tekrar dene" loading onPress={onPress} />
      </>,
    );
    await fireEvent.press(screen.getByRole("button", { name: "Ekle" }));
    await fireEvent.press(screen.getByRole("button", { name: "Tekrar dene" }));
    expect(onPress).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Tekrar dene" })).toBeBusy();
    expect(screen.getByTestId("icon-button-spinner")).toBeOnTheScreen();
  });

  it("reports a toggle's state", async () => {
    await render(<IconButton icon="bold" label="Kalın" selected />);
    expect(screen.getByRole("button", { name: "Kalın" })).toBeSelected();
  });

  it("shows its label as a hint on long press, then hides it", async () => {
    jest.useFakeTimers();
    await render(<IconButton icon="settings" label="Ayarlar" />);
    expect(screen.queryByTestId("icon-button-hint")).toBeNull();
    await fireEvent(screen.getByRole("button", { name: "Ayarlar" }), "longPress");
    expect(screen.getByTestId("icon-button-hint")).toHaveTextContent("Ayarlar");
    await act(() => {
      jest.advanceTimersByTime(ICON_HINT_MS + 10);
    });
    expect(screen.queryByTestId("icon-button-hint")).toBeNull();
    jest.useRealTimers();
  });

  it("shows the hint while it has keyboard focus", async () => {
    await render(<IconButton icon="members" label="Üyeler" />);
    await fireEvent(screen.getByRole("button", { name: "Üyeler" }), "focus");
    expect(screen.getByTestId("icon-button-hint")).toHaveTextContent("Üyeler");
    await fireEvent(screen.getByRole("button", { name: "Üyeler" }), "blur");
    expect(screen.queryByTestId("icon-button-hint")).toBeNull();
  });

  it("shows a short visible label in the labeled variant", async () => {
    await render(<IconButton icon="add" label="Yeni görev" shortLabel="Görev" variant="labeled" />);
    expect(screen.getByRole("button", { name: "Yeni görev" })).toHaveTextContent(/Görev$/);
  });
});
