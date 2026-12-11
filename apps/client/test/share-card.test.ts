import { themes } from "@secondbrain/ui";

import { drawCard } from "@/lib/share-image/share.web";

/** A 2D context that records the fills, enough for drawCard. */
function fakeCanvas() {
  const fills: string[] = [];
  let fillStyle: unknown = "";
  const ctx = {
    get fillStyle() {
      return fillStyle;
    },
    set fillStyle(value: unknown) {
      fillStyle = value;
    },
    font: "",
    textBaseline: "",
    globalAlpha: 1,
    measureText: () => ({ width: 0 }),
    fillRect: () => {
      fills.push(String(fillStyle));
    },
    fillText: () => undefined,
    createLinearGradient: jest.fn(),
  };
  const canvas = { width: 0, height: 0, getContext: () => ctx } as unknown as HTMLCanvasElement;
  return { canvas, ctx, fills };
}

describe("share card image", () => {
  it("is drawn on the flat brand color, not a gradient", () => {
    const { canvas, ctx, fills } = fakeCanvas();
    drawCard(canvas, {
      title: "Kasım ayım",
      subtitle: "Routune",
      stats: [{ label: "Rutin", value: "12" }],
      lines: [],
      footer: "routune.dev",
      name: "kasim",
    });
    expect(fills[0]).toBe(themes.light.primary);
    expect(ctx.createLinearGradient).not.toHaveBeenCalled();
  });
});
