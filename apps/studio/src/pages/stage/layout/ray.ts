// What a ray meets in the room: the first block that it enters, else the wall, the floor or the ceiling that it leaves
// the room by. The trace casts the rays of a photo, and the drawing of a strip casts the ray under the pointer.

import type { Vec3 } from "../../../core/stage.ts";
import { type Pt, round, snap, state } from "./model.ts";
import { viewRay } from "./iso.ts";

export interface Box {
  lo: Vec3;
  hi: Vec3;
}

/** The blocks that a ray can meet. A camera block stays out: the view is taken from it. */
export function blocks(): Box[] {
  return state.objects
    .filter((o) => o.kind !== "camera")
    .map((o): Box => ({ lo: o.position, hi: [o.position[0] + o.size[0], o.position[1] + o.size[1], o.position[2] + o.size[2]] }));
}

/** The distances along the ray to the entry and to the exit of the box, with the axis of each face, or `null`. */
function span(o: Vec3, d: Vec3, b: Box): { near: number; nearAxis: 0 | 1 | 2; far: number; farAxis: 0 | 1 | 2 } | null {
  const out: { near: number; nearAxis: 0 | 1 | 2; far: number; farAxis: 0 | 1 | 2 } = { near: -Infinity, nearAxis: 0, far: Infinity, farAxis: 0 };
  for (const k of [0, 1, 2] as const) {
    if (Math.abs(d[k]) < 1e-12) {
      if (o[k] < b.lo[k] || o[k] > b.hi[k]) return null;
      continue;
    }
    const [a, c] = [(b.lo[k] - o[k]) / d[k], (b.hi[k] - o[k]) / d[k]];
    if (Math.min(a, c) > out.near) Object.assign(out, { near: Math.min(a, c), nearAxis: k });
    if (Math.max(a, c) < out.far) Object.assign(out, { far: Math.max(a, c), farAxis: k });
  }
  return out.near <= out.far ? out : null;
}

export interface Hit {
  /** The distance along the ray. */
  t: number;
  /** The axis square to the face that the ray meets. */
  axis: 0 | 1 | 2;
  /** The block or the room that holds the face. */
  box: Box;
}

/** The first face on the ray from `o` along `d`. Outdoors, the ground stands in for the room. */
export function hit(o: Vec3, d: Vec3): Hit | null {
  let best: Hit | null = null;
  for (const box of blocks()) {
    const s = span(o, d, box);
    if (s && s.near > 0 && (best === null || s.near < best.t)) best = { t: s.near, axis: s.nearAxis, box };
  }
  if (best) return best;
  if (state.outdoor) {
    const t = Math.abs(d[2]) < 1e-12 ? -1 : -o[2] / d[2];
    return t > 0 ? { t, axis: 2, box: { lo: [-Infinity, -Infinity, 0], hi: [Infinity, Infinity, 0] } } : null;
  }
  const room: Box = { lo: [0, 0, 0], hi: state.size };
  const s = span(o, d, room);
  return s && s.far > 0 ? { t: s.far, axis: s.farAxis, box: room } : null;
}

/** The face under the pointer, for a point of a strip: the top or a side of a block, a wall or the floor. The point
 * snaps on the face, and Alt keeps it free. `null` when the ray meets nothing. */
export function faceAt(s: Pt, free: boolean): Vec3 | null {
  const [o, d] = viewRay(s, state.view);
  const h = hit(o, d);
  if (!h) return null;
  const { lo, hi } = h.box;
  const at = (i: 0 | 1 | 2): number => {
    const v = o[i] + d[i] * h.t;
    const on = i === h.axis ? v : Math.max(lo[i], Math.min(hi[i], snap(v, free)));
    return round(Math.max(0, Math.min(state.size[i], on)));
  };
  return [at(0), at(1), at(2)];
}
