// `up` is the axis of a lamp from its base to its top, and `facing` is the side of the base that the chevron marks.
// Both are one of AXES, and they stay square to each other.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { AXES, count, dot, quarter, same, straight, valid } from "./strip.ts";
import { device, points, shape, state } from "./model.ts";
import { chainOf, row, valid as validChain } from "./flood.ts";

/** A size to draw at, not a measurement. */
export const LAMP = { height: 0.3, radius: 0.07 };

const UP: Vec3 = [0, 0, 1];

const isAxis = (v: Vec3 | undefined): v is Vec3 => v !== undefined && AXES.some((a) => same(a, v));

export function orientation(l: Placed): { up: Vec3; facing: Vec3 } {
  return isAxis(l.up) && isAxis(l.facing) && dot(l.up, l.facing) === 0 ? { up: l.up, facing: l.facing } : { up: UP, facing: [1, 0, 0] };
}

/** The center of the base disc. A lamp on its side rests on the surface. */
export function base(l: Placed, up: Vec3): Vec3 {
  const p = l.position ?? [0, 0, 0];
  return up[2] === 0 ? [p[0], p[1], p[2] + LAMP.radius] : p;
}

export function spin(l: Placed): void {
  const o = orientation(l);
  l.up = o.up;
  l.facing = quarter(o.facing, o.up);
}

/** A tip of 90° about `facing`, so that the chevron keeps its side. A tip that takes the lamp under the floor goes the other way. */
export function tip(l: Placed): void {
  const o = orientation(l);
  const z = l.position?.[2] ?? 0;
  const back: Vec3 = [-o.facing[0], -o.facing[1], -o.facing[2]];
  for (const k of [o.facing, back]) {
    const up = quarter(o.up, k);
    if (z + up[2] * LAMP.height > -1e-6) {
      l.up = up;
      l.facing = o.facing;
      return;
    }
  }
}

export function place(id: string, at: Vec3): Placed {
  const kind = shape(id);
  const chain = chainOf(id);
  if (chain) return { device: id, path: row(at, chain.units, chain.spacing, state.size) };
  if (kind === "strip") return { device: id, path: straight(at, count(device(id)?.length ?? 0), state.size) };
  if (kind === "lamp") return { device: id, position: at, ...orientation({ device: id }) };
  return { device: id, position: at };
}

export function normalize(l: Placed): Placed {
  const first = points(l)[0] ?? [0, 0, 0];
  const kind = shape(l.device);
  const length = device(l.device)?.length ?? null;
  const chain = chainOf(l.device);
  if (chain) {
    const fits = l.path !== undefined && validChain(l.path, chain.units, chain.spacing);
    return { device: l.device, path: fits && l.path ? l.path : row(first, chain.units, chain.spacing, state.size) };
  }
  if (kind === "strip" && length !== null) {
    const n = count(length);
    return l.path && valid(l.path, n) ? { device: l.device, path: l.path } : { device: l.device, path: straight(first, n, state.size) };
  }
  // A strip of unknown length keeps the joints of the file: the layout cannot check them.
  if (l.path && length === null && l.path.length > 1) return { device: l.device, path: l.path };
  if (kind === "lamp") return { device: l.device, position: first, ...orientation(l) };
  return { device: l.device, position: first };
}
