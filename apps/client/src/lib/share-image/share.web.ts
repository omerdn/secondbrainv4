import type { ShareCard, ShareOutcome } from "./types";

const WIDTH = 1080;
const HEIGHT = 1350;

/** Draws the card on a canvas (OZ6: on the device). */
export function drawCard(canvas: HTMLCanvasElement, card: ShareCard): void {
  canvas.width = WIDTH;
  canvas.height = HEIGHT;
  const ctx = canvas.getContext("2d");
  if (ctx === null) return;
  const gradient = ctx.createLinearGradient(0, 0, WIDTH, HEIGHT);
  gradient.addColorStop(0, "#4F46E5");
  gradient.addColorStop(1, "#9333EA");
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, WIDTH, HEIGHT);
  ctx.fillStyle = "#FFFFFF";
  ctx.textBaseline = "top";
  const font = (size: number, weight = 400) =>
    `${String(weight)} ${String(size)}px system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`;
  const fit = (text: string, max: number) => {
    let out = text;
    while (out.length > 1 && ctx.measureText(out).width > max) out = out.slice(0, -1);
    return out === text ? text : `${out.slice(0, -1)}…`;
  };
  ctx.font = font(84, 800);
  ctx.fillText(fit(card.title, WIDTH - 160), 80, 100);
  ctx.font = font(40);
  ctx.globalAlpha = 0.85;
  ctx.fillText(fit(card.subtitle, WIDTH - 160), 80, 210);
  ctx.globalAlpha = 1;
  // Two columns of big numbers.
  card.stats.slice(0, 4).forEach((stat, i) => {
    const x = 80 + (i % 2) * 470;
    const y = 330 + Math.floor(i / 2) * 250;
    ctx.fillStyle = "rgba(255,255,255,0.14)";
    ctx.fillRect(x, y, 440, 210);
    ctx.fillStyle = "#FFFFFF";
    ctx.font = font(88, 800);
    ctx.fillText(fit(stat.value, 380), x + 30, y + 30);
    ctx.font = font(34);
    ctx.fillText(fit(stat.label, 380), x + 30, y + 145);
  });
  ctx.font = font(38, 600);
  card.lines.slice(0, 4).forEach((line, i) => {
    ctx.fillText(fit(line, WIDTH - 160), 80, 860 + i * 70);
  });
  ctx.font = font(36, 700);
  ctx.globalAlpha = 0.9;
  ctx.fillText(card.footer, 80, HEIGHT - 110);
  ctx.globalAlpha = 1;
}

/**
 * Turns the card into a PNG and hands it to the system share sheet where the browser can share
 * files; elsewhere (most desktops) the PNG is downloaded. Nothing goes to the server (OZ6).
 */
export async function shareCard(card: ShareCard): Promise<ShareOutcome> {
  const canvas = document.createElement("canvas");
  drawCard(canvas, card);
  const blob = await new Promise<Blob | null>((resolve) => {
    canvas.toBlob(resolve, "image/png");
  });
  if (blob === null) throw new Error("the canvas made no image");
  const file = new File([blob], `${card.name}.png`, { type: "image/png" });
  if (typeof navigator.canShare === "function" && navigator.canShare({ files: [file] })) {
    try {
      await navigator.share({ files: [file], title: card.title });
      return "shared";
    } catch (error) {
      if (error instanceof DOMException && error.name === "AbortError") return "cancelled";
      throw error;
    }
  }
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = file.name;
  link.click();
  setTimeout(() => {
    URL.revokeObjectURL(url);
  }, 10_000);
  return "downloaded";
}
