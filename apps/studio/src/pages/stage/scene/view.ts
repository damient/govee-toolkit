// The iso view of the room, lit by the preview frames of the player.

import { clamp } from "../../../core/math.ts";
import type { Frame, Pixel } from "../../../core/stage.ts";
import { install } from "../layout/input.ts";
import { isoCanvas } from "../layout/canvas.ts";
import { project, rotate } from "../layout/iso.ts";
import { drawBulb } from "../layout/lights.ts";
import { on, state } from "../layout/model.ts";
import { DARK, ROOM, litFace, paintRoomLight, paintTop, setSources } from "./light.ts";

/** A pixel below this level shows as off. */

export interface Lit {
  frame: (frame: Frame) => void;
  /** The pixels of the room, in the order of the frames. */
  pixels: (list: Pixel[]) => void;
  /** Fit the room to the view again. */
  fit: () => void;
}

/** The outline of a dark pixel, so that a light that is off still shows. */
const OUTLINE = "rgba(150, 150, 165, 0.6)";

const radius = (): number => clamp(state.view.scale * 0.03, [3, 10]);

/** The body of a light, as a diffuser that is off. */
const BODY = "rgba(236, 236, 242, 0.92)";

/** The ring of a lamp pixel. The server also gives a strip and a bulb `ring: 0`, which is not a ring. */
const ringOf = (p: Pixel): number | undefined => (p.kind === "lamp" ? p.ring : undefined);

const ringKey = (p: Pixel): string => `${p.light} ${ringOf(p) ?? ""}`;

/**
 * The pixels on the far side of a lamp: the diffuser hides them. A pixel is
 * on the far side when it lies behind the center of its ring, as seen along
 * (1, 1, 1) in view space, the direction toward the viewer.
 */
function farSide(pixels: Pixel[]): boolean[] {
  const rings = new Map<string, { sum: [number, number, number]; n: number }>();
  for (const p of pixels) {
    if (ringOf(p) === undefined) continue;
    const ring = rings.get(ringKey(p)) ?? { sum: [0, 0, 0], n: 0 };
    ring.sum = [ring.sum[0] + p.pos[0], ring.sum[1] + p.pos[1], ring.sum[2] + p.pos[2]];
    ring.n += 1;
    rings.set(ringKey(p), ring);
  }
  return pixels.map((p) => {
    const ring = ringOf(p) === undefined ? undefined : rings.get(ringKey(p));
    if (!ring) return false;
    const [du, dv] = rotate(p.pos[0] - ring.sum[0] / ring.n, p.pos[1] - ring.sum[1] / ring.n, state.view.rot);
    return du + dv + (p.pos[2] - ring.sum[2] / ring.n) < -1e-3;
  });
}

/** The top of each lamp, as a closed lid over the ring at the top. The pixels of a ring follow each other in the list. */
function paintLids(ctx: CanvasRenderingContext2D, pixels: Pixel[], width: number): void {
  const top = new Map<string, number>();
  for (const p of pixels) {
    const ring = ringOf(p);
    if (ring !== undefined) top.set(p.light, Math.max(top.get(p.light) ?? 0, ring));
  }
  ctx.fillStyle = BODY;
  ctx.strokeStyle = BODY;
  ctx.lineWidth = width;
  ctx.lineJoin = "round";
  for (const [light, ring] of top) {
    ctx.beginPath();
    for (const p of pixels.filter((q) => q.light === light && ringOf(q) === ring)) ctx.lineTo(...project(p.pos, state.view));
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  }
}

/** Each pixel as a white body, and a glow of its hue over it, as opaque as the pixel is bright. */
function paintPixels(ctx: CanvasRenderingContext2D, pixels: Pixel[], rgb: Uint8Array | null): void {
  const r = radius();
  ctx.lineWidth = 1;
  const hidden = farSide(pixels);
  paintLids(ctx, pixels, r * 1.1);
  const glows = pixels.map((pixel, i) => {
    if (hidden[i] === true) return { center: [0, 0] as const, level: 0, hue: "", size: 0 };
    const [red = 0, green = 0, blue = 0] = rgb ? rgb.subarray(i * 3, i * 3 + 3) : [];
    const at = project(pixel.pos, state.view);
    let center = at;
    const bulb = Math.max(28, r * 6);
    if (pixel.kind === "bulb") {
      center = drawBulb(ctx, at, bulb, BODY, OUTLINE);
    } else {
      ctx.beginPath();
      ctx.arc(at[0], at[1], r * 0.55, 0, Math.PI * 2);
      ctx.fillStyle = BODY;
      ctx.fill();
    }
    const level = Math.max(red, green, blue);
    const hue = level > 0 ? [red, green, blue].map((c) => Math.round((255 * c) / level)).join(",") : "0,0,0";
    // A bulb lights the room: its glow covers the glass, at the square root of its level.
    if (pixel.kind === "bulb") return { center, level: Math.sqrt(level / 255), hue, size: bulb * 0.75 };
    return { center, level: level / 255, hue, size: r * 2.5 };
  });
  for (const { center: [x, y], level, hue, size } of glows) {
    if (level < DARK / 255) continue;
    const glow = ctx.createRadialGradient(x, y, 0, x, y, size);
    glow.addColorStop(0, `rgba(${hue},${level})`);
    glow.addColorStop(0.35, `rgba(${hue},${level * 0.8})`);
    glow.addColorStop(1, `rgba(${hue},0)`);
    ctx.fillStyle = glow;
    ctx.fillRect(x - size, y - size, size * 2, size * 2);
  }
}

export function litView(host: HTMLElement, signal: AbortSignal): Lit {
  let rgb: Uint8Array | null = null;
  let pixels: Pixel[] = [];
  state.lit = true;
  signal.addEventListener("abort", () => {
    state.lit = false;
  });
  const canvas = isoCanvas(host, signal, (ctx) => {
    setSources(pixels, rgb);
    return {
      room: ROOM,
      under: () => {
        paintRoomLight(ctx);
      },
      face: litFace,
      top: (b, color) => {
        paintTop(ctx, b, color);
      },
      over: () => {
        paintPixels(ctx, pixels, rgb);
      },
    };
  });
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
