// A strip is a chain of links of LINK metres. Each link runs along one axis, so a bend is a rotation of 90° or 180°.
// `path` holds the joints: link k runs from path[k] to path[k + 1].

import type { Vec3 } from "../../../core/stage.ts";
import { round } from "./model.ts";

export const LINK = 0.25;

export const AXES: Vec3[] = [
  [1, 0, 0],
  [-1, 0, 0],
  [0, 1, 0],
  [0, -1, 0],
  [0, 0, 1],
  [0, 0, -1],
];

type Axis = 0 | 1 | 2;
const v3 = (f: (i: Axis) => number): Vec3 => [f(0), f(1), f(2)];

export const dot = (a: Vec3, b: Vec3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const same = (a: Vec3, b: Vec3): boolean => a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
export const add = (a: Vec3, b: Vec3, k = 1): Vec3 => v3((i) => a[i] + b[i] * k);
export const sub = (a: Vec3, b: Vec3): Vec3 => v3((i) => a[i] - b[i]);
export const dist = (a: Vec3, b: Vec3): number => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

export const count = (length: number): number => Math.max(1, Math.round(length / LINK));

export function links(path: Vec3[]): Vec3[] {
  return path.slice(1).map((p, i) => {
    const prev = path[i] ?? p;
    return v3((k) => Math.round((p[k] - prev[k]) / LINK));
  });
}

export function build(start: Vec3, dirs: Vec3[]): Vec3[] {
  const path: Vec3[] = [v3((i) => round(start[i]))];
  for (const d of dirs) {
    const last = path.at(-1) ?? start;
    path.push(v3((k) => round(last[k] + d[k] * LINK)));
  }
  return path;
}

export function valid(path: Vec3[], n: number): boolean {
  if (path.length !== n + 1) return false;
  return links(path).every((d, i) => {
    const [a, b] = [path[i], path[i + 1]];
    if (!a || !b) return false;
    const exact = ([0, 1, 2] as const).every((k) => Math.abs(a[k] + d[k] * LINK - b[k]) < 1e-6);
    return exact && Math.abs(d[0]) + Math.abs(d[1]) + Math.abs(d[2]) === 1;
  });
}

/** A straight chain from `start`, along the horizontal axis with the most room. */
export function straight(start: Vec3, n: number, size: Vec3): Vec3[] {
  const length = n * LINK;
  const room: [Vec3, number][] = [
    [[1, 0, 0], size[0] - start[0]],
    [[-1, 0, 0], start[0]],
    [[0, 1, 0], size[1] - start[1]],
    [[0, -1, 0], start[1]],
  ];
  const fits = room.find(([, space]) => space >= length - 1e-6);
  const widest = room.reduce((best, item) => (item[1] > best[1] ? item : best));
  const dir = fits ? fits[0] : widest[0];
  return build(start, Array.from({ length: n }, () => dir));
}

/** `v` turned by 90° about the unit axis `a`. */
export function quarter(v: Vec3, a: Vec3): Vec3 {
  const c = cross(a, v);
  return v3((i) => a[i] * dot(a, v) + c[i]);
}

/** Turn link `k` to `dir`, and every link after it by the same rotation: the rest of the chain keeps its shape. */
export function bend(path: Vec3[], k: number, dir: Vec3): Vec3[] {
  const dirs = links(path);
  const from = dirs[k];
  const start = path[0];
  if (!from || !start || same(from, dir)) return path;
  let turn: (v: Vec3) => Vec3;
  if (dot(from, dir) === -1) {
    const axis: Vec3 = from[2] === 0 ? [0, 0, 1] : [1, 0, 0];
    turn = (v) => v3((i) => 2 * axis[i] * dot(axis, v) - v[i]);
  } else {
    const axis = cross(from, dir);
    turn = (v) => quarter(v, axis);
  }
  return build(
    start,
    dirs.map((d, i) => (i >= k ? turn(d) : d)),
  );
}

/** Turn the whole chain by 90° about `axis` through its start. A turn that takes a joint under the floor goes the other way. */
export function rotateChain(path: Vec3[], axis: Vec3): Vec3[] {
  const start = path[0];
  if (!start) return path;
  for (const a of [axis, v3((i) => -axis[i])]) {
    const next = build(
      start,
      links(path).map((v) => quarter(v, a)),
    );
    if (next.every((p) => p[2] > -1e-6)) return next;
  }
  return path;
}

/** The horizontal axis square to `d`: a turn about it stands `d` up. */
export function tilt(d: Vec3): Vec3 {
  return d[2] === 0 ? [d[1], -d[0], 0] : [1, 0, 0];
}
