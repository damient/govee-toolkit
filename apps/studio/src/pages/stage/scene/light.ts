// The light that the pixels throw on the floor, the back walls and the objects.
// Each surface gets a coarse grid of irradiance, which the canvas stretches
// with bilinear smoothing: the cost depends on the room, not on the screen.
// The objects cast shadows: see `shadow.ts`.

import type { Pixel } from "../../../core/stage.ts";
import { type Box, box, projectUV } from "../layout/iso.ts";
import { state } from "../layout/model.ts";
import { shares, useGeometry } from "./shadow.ts";

/** The side of a cell of the grid, in metres. */
const CELL = 0.1;
const EXPOSURE = 3;
/** Below 1, the tone curve lifts the dim light: a lower value flattens the room. */
const GAMMA = 0.6;
const ALBEDO = 0.85;
/** A pixel below this level throws no light. */
export const DARK = 6;

/** The surfaces of the room in the lit view. Each one stays a step above the canvas, so that a dark wall still shows. */
export const ROOM = { floor: "rgb(22, 24, 31)", wallA: "rgb(26, 28, 36)", wallB: "rgb(31, 33, 42)", object: 0.32 };

type Vec = [number, number, number];

/** The linear r, g, b of each pixel times its power, and the pixels that are on. */
let power = new Float32Array(0);
let active = new Int32Array(0);

/** Each light has a power of 1, shared by its pixels. */
export function setSources(pixels: Pixel[], rgb: Uint8Array | null): void {
  useGeometry(pixels);
  const count = new Map<string, number>();
  for (const p of pixels) count.set(p.light, (count.get(p.light) ?? 0) + 1);
  power = new Float32Array(pixels.length * 3);
  const on: number[] = [];
  if (rgb) {
    for (const [i, p] of pixels.entries()) {
      const [r = 0, g = 0, b = 0] = rgb.subarray(i * 3, i * 3 + 3);
      if (Math.max(r, g, b) < DARK) continue;
      const w = 1 / (count.get(p.light) ?? 1) / 65025;
      power.set([r * r * w, g * g * w, b * b * w], i * 3);
      on.push(i);
    }
  }
  active = new Int32Array(on);
}

const tone = (e: number): number => (1 - Math.exp(-e * EXPOSURE)) ** GAMMA;

/** The toned light of row `c` of `w`, as 0 to 1 per channel. */
function lightOf(w: Float32Array, c: number): Vec {
  // The hot loop of the lit view: scalars only, no allocation.
  const n = power.length / 3;
  let [r, g, b] = [0, 0, 0];
  for (const j of active) {
    const k = w[c * n + j] ?? 0;
    r += (power[j * 3] ?? 0) * k;
    g += (power[j * 3 + 1] ?? 0) * k;
    b += (power[j * 3 + 2] ?? 0) * k;
  }
  return [tone(r), tone(g), tone(b)];
}

const albedoOf = (hex: string): number[] => {
  const n = Number.parseInt(hex.slice(1), 16) || 0;
  return [n >> 16, (n >> 8) & 255, n & 255].map((c) => c / 255);
};

/** The color of a face of an object: its own color in the dark, plus the light it reflects. The top gets its light from `paintTop`. */
export function litFace(hex: string, k: number, at: Vec, axis: number): string {
  const albedo = albedoOf(hex);
  const light = axis === 2 ? [0, 0, 0] : lightOf(shares(`face ${at.join(" ")} ${axis}`, [at], axis), 0);
  const c = albedo.map((a, i) => Math.min(255, Math.round(255 * a * (k * ROOM.object + ALBEDO * (light[i] ?? 0)))));
  return `rgb(${c.join(",")})`;
}

const grid = document.createElement("canvas");
const gridCtx = grid.getContext("2d");

/**
 * One surface: `point(x, y)` gives the view-space point of cell (x, y) of a
 * `cols` × `rows` grid, `axis` the normal. `id` names it for the cache.
 */
function surface(
  ctx: CanvasRenderingContext2D,
  id: string,
  cols: number,
  rows: number,
  axis: number,
  point: (x: number, y: number) => Vec,
  albedo = [ALBEDO, ALBEDO, ALBEDO],
): void {
  if (!gridCtx) return;
  grid.width = cols;
  grid.height = rows;
  const image = gridCtx.createImageData(cols, rows);
  const centers: Vec[] = [];
  for (let y = 0; y < rows; y += 1) for (let x = 0; x < cols; x += 1) centers.push(point(x + 0.5, y + 0.5));
  const w = shares(`${id} ${cols} ${rows}`, centers, axis);
  for (let y = 0; y < rows; y += 1) {
    for (let x = 0; x < cols; x += 1) {
      const light = lightOf(w, y * cols + x);
      const i = (y * cols + x) * 4;
      for (let c = 0; c < 3; c += 1) image.data[i + c] = Math.round(255 * (albedo[c] ?? 0) * (light[c] ?? 0));
      image.data[i + 3] = 255;
    }
  }
  gridCtx.putImageData(image, 0, 0);
  const o = projectUV(...point(0, 0), state.view);
  const ex = projectUV(...point(1, 0), state.view);
  const ey = projectUV(...point(0, 1), state.view);
  ctx.save();
  ctx.globalCompositeOperation = "lighter";
  ctx.transform(ex[0] - o[0], ex[1] - o[1], ey[0] - o[0], ey[1] - o[1], o[0], o[1]);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(grid, 0, 0);
  ctx.restore();
}

const cells = (length: number): number => Math.max(1, Math.ceil(length / CELL));

/** Adds the light on the floor and on the two back walls. Call it after the room, before the objects. */
export function paintRoomLight(ctx: CanvasRenderingContext2D): void {
  if (active.length === 0) return;
  const b: Box = box([0, 0, 0], state.size, state.view.rot);
  const [nu, nv, nz] = [cells(b.u1 - b.u0), cells(b.v1 - b.v0), cells(b.z1 - b.z0)];
  const [cu, cv, cz] = [(b.u1 - b.u0) / nu, (b.v1 - b.v0) / nv, (b.z1 - b.z0) / nz];
  surface(ctx, "floor", nu, nv, 2, (x, y) => [b.u0 + x * cu, b.v0 + y * cv, 0]);
  surface(ctx, "wall a", nv, nz, 0, (x, y) => [b.u0, b.v0 + x * cv, b.z1 - y * cz]);
  surface(ctx, "wall b", nu, nz, 1, (x, y) => [b.u0 + x * cu, b.v0, b.z1 - y * cz]);
}

/** Adds the light on the top of an object, `b` in view space. */
export function paintTop(ctx: CanvasRenderingContext2D, b: Box, hex: string): void {
  if (active.length === 0) return;
  const albedo = albedoOf(hex).map((a) => a * ALBEDO);
  const [nu, nv] = [cells(b.u1 - b.u0), cells(b.v1 - b.v0)];
  const [cu, cv] = [(b.u1 - b.u0) / nu, (b.v1 - b.v0) / nv];
  surface(ctx, `top ${b.u0} ${b.v0} ${b.z1}`, nu, nv, 2, (x, y) => [b.u0 + x * cu, b.v0 + y * cv, b.z1], albedo);
}
