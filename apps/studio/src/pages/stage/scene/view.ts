import type { Frame, Pixel } from "../../../core/stage.ts";
import { install } from "../layout/input.ts";
import { isoCanvas } from "../layout/canvas.ts";
import { on, state } from "../layout/model.ts";

export interface Lit {
  frame: (frame: Frame) => void;
  /** The pixels of the room, in the order of the frames. */
  pixels: (list: Pixel[]) => void;
  fit: () => void;
}

/** The room lit by its pixels. The 3D view draws the pixels and the light that they throw. */
export function litView(host: HTMLElement, signal: AbortSignal): Lit {
  let rgb: Uint8Array | null = null;
  let pixels: Pixel[] = [];
  state.lit = true;
  signal.addEventListener("abort", () => {
    state.lit = false;
  });
  const canvas = isoCanvas(host, signal, () => ({ pixels, rgb }));
  install(canvas.canvas, signal, false);
  on("render", canvas.draw);
  canvas.draw();
  return {
    pixels: (list) => {
      pixels = list;
      rgb = null;
      canvas.draw();
    },
    frame: (frame) => {
      if (frame.rgb.length >= pixels.length * 3) rgb = frame.rgb;
      canvas.draw();
    },
    fit: canvas.fit,
  };
}
