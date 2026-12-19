// The pixels and the objects do not move in the lit view: the shares of a surface are computed once,
// and a frame only multiplies them by the colors.

import type { Pixel } from "../../../core/stage.ts";
import { type Box, box, rotate } from "../layout/iso.ts";
import { state } from "../layout/model.ts";
import { unit } from "../layout/angles.ts";
import { type Part, partsOf } from "../layout/furniture.ts";

/** Added to d², in m²: a source that touches a surface stays finite. */
const SOFT = 0.06;
/** The share of the light that reaches a surface whatever its angle. */
const WRAP = 0.2;
/** An object shrinks by this much, in metres, so that a ray along its face or from its face is not blocked. */
const SKIN = 0.01;
/** A flat light shines ahead only. Ahead, its share is this many times the share of a light that shines all around. */
const FRONT = 2;

type Vec = [number, number, number];

interface Geometry {
  key: string;
  pixels: Pixel[];
  /** u, v, z of each pixel, in view space. */
  at: Float32Array;
  /** The front of each pixel of a flat light, in view space, or 0, 0, 0 for a pixel that shines all around. */
  front: Float32Array;
  boxes: Box[];
  memo: Map<string, Float32Array>;
}

let geometry: Geometry = { key: "", pixels: [], at: new Float32Array(0), front: new Float32Array(0), boxes: [], memo: new Map() };

/** A pixel of a chain of flat lights sits at the joint of its light: it takes the front of that light. */
function frontOf(p: Pixel): Vec | null {
  const l = state.lights.find((q) => q.device === p.light);
  if (!l?.path || !l.facings) return null;
  const k = l.path.findIndex((j) => Math.hypot(j[0] - p.pos[0], j[1] - p.pos[1], j[2] - p.pos[2]) < 1e-6);
  return unit(l.facings[k]);
}

/** Starts over when the pixels, the objects, the room or the turn of the view change. */
export function useGeometry(pixels: Pixel[]): void {
  const key = JSON.stringify([state.view.rot, state.size, state.objects.map((o) => [o.position, o.size, o.kind, o.facing, o.levels, o.leaves, o.trunk, o.shape, o.wall]), state.lights.map((l) => l.facings ?? null)]);
  if (key === geometry.key && pixels === geometry.pixels) return;
  const at = new Float32Array(pixels.length * 3);
  const front = new Float32Array(pixels.length * 3);
  for (const [i, p] of pixels.entries()) {
    const [u, v] = rotate(p.pos[0], p.pos[1], state.view.rot);
    at.set([u, v, p.pos[2]], i * 3);
    const f = frontOf(p);
    if (f) front.set([...rotate(f[0], f[1], state.view.rot), f[2]], i * 3);
  }
  // A piece of furniture blocks the light with its parts: a shelf lets light through between its boards.
  const solids = state.objects.filter((o) => o.kind !== "screen").flatMap((o): Part[] => partsOf(o) ?? [{ position: o.position, size: o.size, color: o.color }])
    // A tube lets the light of a lamp inside it out through its opening: it blocks no light.
    .filter((o) => o.wall === undefined);
  const boxes = solids.map((o) => {
    const b = box(o.position, o.size, state.view.rot);
    // A round part blocks as the box inside it: a cylinder by 1/√2 across, an ellipsoid by 1/√3 on each side.
    const keep = o.shape === "sphere" ? 1 / Math.sqrt(3) : o.shape === "cylinder" ? Math.SQRT1_2 : 1;
    const [su, sv] = [((b.u1 - b.u0) * (1 - keep)) / 2, ((b.v1 - b.v0) * (1 - keep)) / 2];
    const sz = o.shape === "sphere" ? ((b.z1 - b.z0) * (1 - keep)) / 2 : 0;
    return { u0: b.u0 + su + SKIN, u1: b.u1 - su - SKIN, v0: b.v0 + sv + SKIN, v1: b.v1 - sv - SKIN, z0: b.z0 + sz + SKIN, z1: b.z1 - sz - SKIN };
  });
  geometry = { key, pixels, at, front, boxes, memo: new Map() };
}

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

/** One row of one share per pixel for each point of `points`. `id` names the surface for the cache. */
export function shares(id: string, points: Vec[], axis: number): Float32Array {
  const known = geometry.memo.get(id);
  if (known) return known;
  const { at, front, boxes } = geometry;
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
      const [fu = 0, fv = 0, fz = 0] = front.subarray(j * 3, j * 3 + 3);
      // `d` runs from the surface to the pixel: the light goes the other way.
      const ahead = fu === 0 && fv === 0 && fz === 0 ? 1 : (FRONT * Math.max(0, -(fu * (d[0] ?? 0) + fv * (d[1] ?? 0) + fz * (d[2] ?? 0)))) / Math.sqrt(d2 + 1e-9);
      out[c * n + j] = (ahead * (cos * (1 - WRAP) + WRAP)) / (d2 + SOFT);
    }
  }
  geometry.memo.set(id, out);
  return out;
}
