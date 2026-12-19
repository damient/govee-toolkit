// The stage as the trace sees it: the boxes that a ray from the camera can meet, and their corners, which the user
// places on the photo to fit its pose.

import type { Vec3 } from "../../../../core/stage.ts";
import type { Seen, SolveInput } from "./api.ts";
import { state } from "../model.ts";

type Px = [number, number];

/** One box: the room, or a block. A camera block stays out: the photo is taken from it. */
interface Box {
  lo: Vec3;
  hi: Vec3;
}

function boxes(): Box[] {
  const blocks = state.objects.filter((o) => o.kind !== "camera").map((o): Box => ({ lo: o.position, hi: [o.position[0] + o.size[0], o.position[1] + o.size[1], o.position[2] + o.size[2]] }));
  return [{ lo: [0, 0, 0], hi: state.size }, ...blocks];
}

export function room(): SolveInput["room"] {
  return {
    size: state.size,
    outdoor: state.outdoor,
    blocks: state.objects.filter((o) => o.kind !== "camera").map((o) => ({ position: o.position, size: o.size })),
  };
}

const corner = (b: Box, k: number): Vec3 => [k & 1 ? b.hi[0] : b.lo[0], k & 2 ? b.hi[1] : b.lo[1], k & 4 ? b.hi[2] : b.lo[2]];

/** The eight corners of each box. An outdoor area has the four corners of its ground. */
export function corners(): Vec3[] {
  return boxes().flatMap((b, i) => Array.from({ length: i === 0 && state.outdoor ? 4 : 8 }, (_, k) => corner(b, k)));
}

/** The twelve edges of each box, as pairs of corners. */
export function edges(): [Vec3, Vec3][] {
  const pairs: [number, number][] = [];
  for (let k = 0; k < 8; k += 1) for (const bit of [1, 2, 4]) if (!(k & bit)) pairs.push([k, k | bit]);
  return boxes().flatMap((b, i) => pairs.filter(([, c]) => !(i === 0 && state.outdoor && c & 4)).map(([a, c]): [Vec3, Vec3] => [corner(b, a), corner(b, c)]));
}

const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: Vec3, b: Vec3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
/** Closer than this, in metres, a point is behind the photo. */
const NEAR = 0.05;

/** A room point in the frame of the photo: right, down, forward. */
const local = (seen: Seen, p: Vec3): Vec3 => {
  const d = sub(p, seen.eye);
  return [dot(d, seen.right), dot(d, seen.down), dot(d, seen.forward)];
};

const pixel = (seen: Seen, size: Px, x: Vec3): Px => [size[0] / 2 + (seen.focal * x[0]) / x[2], size[1] / 2 + (seen.focal * x[1]) / x[2]];

/** The pixel of a room point, or `null` behind the photo. */
export function project(seen: Seen, size: Px, p: Vec3): Px | null {
  const x = local(seen, p);
  return x[2] > NEAR ? pixel(seen, size, x) : null;
}

/** The part of the segment in front of the photo, in pixels, or `null`. */
export function projectEdge(seen: Seen, size: Px, a: Vec3, b: Vec3): [Px, Px] | null {
  let [p, q] = [local(seen, a), local(seen, b)];
  if (p[2] <= NEAR && q[2] <= NEAR) return null;
  const cut = (from: Vec3, to: Vec3): Vec3 => {
    const k = (NEAR - from[2]) / (to[2] - from[2]);
    return [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k, NEAR];
  };
  if (p[2] <= NEAR) p = cut(p, q);
  if (q[2] <= NEAR) q = cut(q, p);
  return [pixel(seen, size, p), pixel(seen, size, q)];
}

/** The distance along the ray to the entry of the box, or `null` when the ray misses it. */
function enter(o: Vec3, d: Vec3, b: Box): number | null {
  let [near, far] = [-Infinity, Infinity];
  for (const k of [0, 1, 2] as const) {
    if (Math.abs(d[k]) < 1e-12) {
      if (o[k] < b.lo[k] || o[k] > b.hi[k]) return null;
      continue;
    }
    const [a, c] = [(b.lo[k] - o[k]) / d[k], (b.hi[k] - o[k]) / d[k]];
    near = Math.max(near, Math.min(a, c));
    far = Math.min(far, Math.max(a, c));
  }
  return near > 0 && near <= far ? near : null;
}

/** The distance along the ray to the wall, the floor or the ceiling it leaves the room by. Outdoors, the ground only. */
function leave(o: Vec3, d: Vec3): number | null {
  const ks: (0 | 1 | 2)[] = state.outdoor ? [2] : [0, 1, 2];
  let best: number | null = null;
  for (const k of ks) {
    if (Math.abs(d[k]) < 1e-12) continue;
    for (const plane of state.outdoor ? [0] : [0, state.size[k]]) {
      const t = (plane - o[k]) / d[k];
      if (t > 0 && (best === null || t < best)) best = t;
    }
  }
  return best;
}

/** The room point that the pixel shows: the first block on its ray, else the wall, the floor or the ceiling. */
export function cast(seen: Seen, size: Px, px: Px): Vec3 | null {
  const [x, y] = [(px[0] - size[0] / 2) / seen.focal, (px[1] - size[1] / 2) / seen.focal];
  const { forward: f, right: r, down: w } = seen;
  const d: Vec3 = [f[0] + r[0] * x + w[0] * y, f[1] + r[1] * x + w[1] * y, f[2] + r[2] * x + w[2] * y];
  const hits = [...boxes().slice(1).map((b) => enter(seen.eye, d, b)), leave(seen.eye, d)].filter((t): t is number => t !== null);
  if (hits.length === 0) return null;
  const t = Math.min(...hits);
  return [seen.eye[0] + d[0] * t, seen.eye[1] + d[1] * t, seen.eye[2] + d[2] * t];
}
