// The iso view of the room, lit by the preview frames of the player.

import type { Frame, Pixel } from "../../../core/stage.ts";
import { install } from "../layout/input.ts";
import { isoCanvas } from "../layout/canvas.ts";
import { project } from "../layout/iso.ts";
import { on, state } from "../layout/model.ts";

/** A pixel below this level shows as off. */
const DARK = 6;

export interface Lit {
  frame: (frame: Frame) => void;
  /** The pixels of the room, in the order of the frames. */
  pixels: (list: Pixel[]) => void;
}

const radius = (): number => Math.max(3, Math.min(10, state.view.scale * 0.03));

export function litView(host: HTMLElement, signal: AbortSignal): Lit {
  let rgb: Uint8Array | null = null;
  let pixels: Pixel[] = [];
  const overlay = (ctx: CanvasRenderingContext2D): void => {
    if (!rgb) return;
    const r = radius();
    ctx.globalCompositeOperation = "lighter";
    for (const [i, pixel] of pixels.entries()) {
      const [red = 0, green = 0, blue = 0] = rgb.subarray(i * 3, i * 3 + 3);
      if (Math.max(red, green, blue) < DARK) continue;
      const [x, y] = project(pixel.pos, state.view);
      const glow = ctx.createRadialGradient(x, y, 0, x, y, r * 3);
      glow.addColorStop(0, `rgba(${red},${green},${blue},0.9)`);
      glow.addColorStop(1, `rgba(${red},${green},${blue},0)`);
      ctx.fillStyle = glow;
      ctx.fillRect(x - r * 3, y - r * 3, r * 6, r * 6);
    }
    ctx.globalCompositeOperation = "source-over";
    for (const [i, pixel] of pixels.entries()) {
      const [red = 0, green = 0, blue = 0] = rgb.subarray(i * 3, i * 3 + 3);
      const [x, y] = project(pixel.pos, state.view);
      ctx.beginPath();
      ctx.arc(x, y, r * 0.55, 0, Math.PI * 2);
      ctx.fillStyle = `rgb(${red},${green},${blue})`;
      ctx.fill();
    }
  };
  const canvas = isoCanvas(host, signal, overlay);
  install(canvas.canvas, signal, false);
  on("render", canvas.draw);
  canvas.draw();
  return {
    pixels: (list) => {
      pixels = list;
      rgb = null;
    },
    frame: (frame) => {
      if (frame.rgb.length >= pixels.length * 3) rgb = frame.rgb;
      canvas.draw();
    },
  };
}
