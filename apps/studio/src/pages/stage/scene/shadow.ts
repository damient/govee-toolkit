// The share of the light of each pixel that reaches a point of a surface, with
// the objects of the room in the way. The pixels and the objects do not move in
// the lit view: the shares of a surface are computed once, and a frame only
// multiplies them by the colors.

import type { Pixel } from "../../../core/stage.ts";
import { type Box, box, rotate } from "../layout/iso.ts";
import { state } from "../layout/model.ts";

/** Added to d², in m²: a source that touches a surface stays finite. */
const SOFT = 0.06;
/** The share of the light that reaches a surface whatever its angle. */
const WRAP = 0.2;
/** An object shrinks by this much, in metres, so that a ray along its face or from its face is not blocked. */
const SKIN = 0.01;

type Vec = [number, number, number];

interface Geometry {
  key: string;
  pixels: Pixel[];
  /** u, v, z of each pixel, in view space. */
  at: Float32Array;
  boxes: Box[];
  memo: Map<string, Float32Array>;
}

let geometry: Geometry = { key: "", pixels: [], at: new Float32Array(0), boxes: [], memo: new Map() };

/** Starts over when the pixels, the objects, the room or the turn of the view change. */
export function useGeometry(pixels: Pixel[]): void {
  const key = JSON.stringify([state.view.rot, state.size, state.objects.map((o) => [o.position, o.size])]);
  if (key === geometry.key && pixels === geometry.pixels) return;
  const at = new Float32Array(pixels.length * 3);
  for (const [i, p] of pixels.entries()) {
    const [u, v] = rotate(p.pos[0], p.pos[1], state.view.rot);
    at.set([u, v, p.pos[2]], i * 3);
  }
  const boxes = state.objects.map((o) => {
    const b = box(o.position, o.size, state.view.rot);
    return { u0: b.u0 + SKIN, u1: b.u1 - SKIN, v0: b.v0 + SKIN, v1: b.v1 - SKIN, z0: b.z0 + SKIN, z1: b.z1 - SKIN };
  });
  geometry = { key, pixels, at, boxes, memo: new Map() };
}

/** True when an object stands between `a` and `b`. */
function blocked(a: Vec, b: Vec, boxes: Box[]): boolean {
  const d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  for (const o of boxes) {
    let [t0, t1] = [1e-3, 1 - 1e-3];
    const lo = [o.u0, o.v0, o.z0];
    const hi = [o.u1, o.v1, o.z1];
    for (let k = 0; k < 3 && t0 <= t1; k += 1) {
      const dk = d[k] ?? 0;
      const [l = 0, h = 0, ak = 0] = [lo[k], hi[k], a[k]];
      if (Math.abs(dk) < 1e-9) {
        if (ak < l || ak > h) t0 = 2;
        continue;
      }
      const [ta, tb] = [(l - ak) / dk, (h - ak) / dk];
      t0 = Math.max(t0, Math.min(ta, tb));
      t1 = Math.min(t1, Math.max(ta, tb));
    }
    if (t0 <= t1) return true;
  }
  return false;
}

/**
 * The shares of `points` on a surface whose normal is `+axis`: one row of one
 * value per pixel for each point. `id` names the surface for the cache.
 */
export function shares(id: string, points: Vec[], axis: number): Float32Array {
  const known = geometry.memo.get(id);
  if (known) return known;
  const { at, boxes } = geometry;
  const n = at.length / 3;
  const out = new Float32Array(points.length * n);
  for (const [c, p] of points.entries()) {
    for (let j = 0; j < n; j += 1) {
      const s: Vec = [at[j * 3] ?? 0, at[j * 3 + 1] ?? 0, at[j * 3 + 2] ?? 0];
      if (blocked(p, s, boxes)) continue;
      const d = [s[0] - p[0], s[1] - p[1], s[2] - p[2]];
      const d2 = (d[0] ?? 0) ** 2 + (d[1] ?? 0) ** 2 + (d[2] ?? 0) ** 2;
      const toward = d[axis] ?? 0;
      const cos = toward > 0 ? toward / Math.sqrt(d2 + 1e-9) : 0;
      out[c * n + j] = (cos * (1 - WRAP) + WRAP) / (d2 + SOFT);
    }
  }
  geometry.memo.set(id, out);
  return out;
}
