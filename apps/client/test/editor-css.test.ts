import { EDITOR_CSS } from "@/lib/editor/editorCss";

describe("editor styles (Y4, UX1)", () => {
  it("writes translucent theme colours in a syntax browsers accept", () => {
    // `rgba(var(--color-x), a)` with a space-separated triple is invalid CSS: nothing is drawn.
    expect(EDITOR_CSS).not.toMatch(/rgba\(var\(/u);
  });

  it("marks the active format and draws the to-do checkbox from the theme", () => {
    expect(EDITOR_CSS).toContain('button[aria-pressed="true"]');
    expect(EDITOR_CSS).toMatch(/input\[type="checkbox"\]:checked \{[^}]*--color-primary/u);
  });
});
