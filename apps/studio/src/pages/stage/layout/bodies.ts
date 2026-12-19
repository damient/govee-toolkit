// The body of each light in room space, in metres. The 3D view draws it, and the overlay of the iso view frames it.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { LAMP, base, orientation } from "./lamp.ts";
import { points, shape, state } from "./model.ts";
import { add, cross } from "./strip.ts";
import { fronts } from "./angles.ts";
import { FACE, centerOf } from "./flood.ts";

/** A sphere, a rod from `a` to `b`, or the case of a flood light at `center` that shines to `front`. */
export type Body = { ball: Vec3; r: number } | { a: Vec3; b: Vec3; r: number } | { center: Vec3; front: Vec3 };

/** A size to draw at, not a measurement. */
export const BULB = { lift: 0.08, radius: 0.06 };
const POINT = 0.04;
const STRIP = 0.012;

export function bodiesOf(l: Placed): Body[] {
  const kind = shape(l.device);
  const path = points(l);
  if (l.path && kind === "flood") {
    const front = fronts(path, l.facings, state.size);
    return path.map((joint, k) => ({ center: centerOf(joint), front: front[k] ?? [1, 0, 0] }));
  }
  if (l.path) return path.slice(1).map((pt, k) => ({ a: path[k] ?? pt, b: pt, r: STRIP }));
  const at = l.position ?? [0, 0, 0];
  if (kind === "lamp") {
    const { up } = orientation(l);
    const foot = base(l, up);
    return [{ a: foot, b: add(foot, up, LAMP.height), r: LAMP.radius }];
  }
  if (kind === "bulb") return [{ ball: add(at, [0, 0, 1], BULB.lift), r: BULB.radius }];
  return [{ ball: at, r: POINT }];
}

const unitOf = (v: Vec3): Vec3 => {
  const n = Math.hypot(...v) || 1;
  return [v[0] / n, v[1] / n, v[2] / n];
};

/** The axes of a case: across its face, up its face, and its front. The bottom edge of the face stays level. */
export function caseAxes(front: Vec3): [Vec3, Vec3, Vec3] {
  const level = Math.hypot(front[0], front[1]) < 1e-6;
  const w = level ? ([1, 0, 0] as Vec3) : unitOf(cross([0, 0, 1], front));
  return [w, cross(front, w), front];
}

/** Points that bound the body: the overlay frames their projection. */
export function hull(body: Body): Vec3[] {
  const signs = [-1, 1];
  if ("ball" in body) return signs.flatMap((x) => signs.flatMap((y) => signs.map((z): Vec3 => add(body.ball, [x, y, z], body.r))));
  if ("a" in body) return [body.a, body.b].flatMap((p) => signs.flatMap((x) => signs.map((y): Vec3 => add(p, [x, y, 0], body.r))));
  const [w, h, f] = caseAxes(body.front);
  return signs.flatMap((a) => signs.flatMap((b) => signs.map((c): Vec3 => add(add(add(body.center, w, (a * FACE.width) / 2), h, (b * FACE.height) / 2), f, ((c - 1) * FACE.depth) / 2))));
}
