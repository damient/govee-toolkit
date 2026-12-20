// The angles that the panel shows, in degrees, and the vectors that the layout stores.
// A lamp: `turn` about the vertical, `tilt` of its axis from the vertical, `spin` about its own axis (z, x, z Euler angles).
// A flood light: `turn` of its front about the vertical, from `x`, and `tilt` of its front above the horizontal.

import type { Block, Vec3 } from "../../../core/stage.ts";
import { clamp } from "../../../core/math.ts";

const RAD = Math.PI / 180;
/** Below this, an axis is vertical. */
const EPS = 1e-6;

/** A unit vector keeps 4 decimals in the file: about 0.01°. */
const fix = (c: number): number => Math.round(c * 1e4) / 1e4 || 0;
const tidy = (v: Vec3): Vec3 => [fix(v[0]), fix(v[1]), fix(v[2])];
/** One decimal, in [0, 360). */
const degrees = (r: number): number => {
  const d = Math.round((r / RAD) * 10) / 10;
  return ((d % 360) + 360) % 360;
};

const turnZ = (v: Vec3, a: number): Vec3 => [v[0] * Math.cos(a) - v[1] * Math.sin(a), v[0] * Math.sin(a) + v[1] * Math.cos(a), v[2]];

export interface LampAngles {
  turn: number;
  tilt: number;
  spin: number;
}

export function lampAngles(up: Vec3, facing: Vec3): LampAngles {
  const theta = Math.acos(clamp(up[2], [-1, 1]));
  if (Math.sin(theta) < EPS) return { turn: degrees(Math.atan2(facing[1], facing[0])), tilt: degrees(theta), spin: 0 };
  const psi = Math.atan2(up[0], -up[1]);
  const f = turnZ(facing, -psi);
  const phi = Math.atan2(f[1] * Math.cos(theta) + f[2] * Math.sin(theta), f[0]);
  return { turn: degrees(psi), tilt: degrees(theta), spin: degrees(phi) };
}

export function lampVectors({ turn, tilt, spin }: LampAngles): { up: Vec3; facing: Vec3 } {
  const [psi, theta, phi] = [turn * RAD, tilt * RAD, spin * RAD];
  const up = turnZ([0, -Math.sin(theta), Math.cos(theta)], psi);
  const facing = turnZ([Math.cos(phi), Math.sin(phi) * Math.cos(theta), Math.sin(phi) * Math.sin(theta)], psi);
  return { up: tidy(up), facing: tidy(facing) };
}

export interface FrontAngles {
  turn: number;
  /** -90 (down) to 90 (up). */
  tilt: number;
}

export function frontAngles(facing: Vec3): FrontAngles {
  const n = Math.hypot(...facing) || 1;
  const z = clamp(facing[2] / n, [-1, 1]);
  const flat = Math.hypot(facing[0], facing[1]) < EPS;
  const tilt = Math.round((Math.asin(z) / RAD) * 10) / 10;
  return { turn: flat ? 0 : degrees(Math.atan2(facing[1], facing[0])), tilt };
}

export function frontVector({ turn, tilt }: FrontAngles): Vec3 {
  const [a, t] = [turn * RAD, clamp(tilt, [-90, 90]) * RAD];
  return tidy([Math.cos(t) * Math.cos(a), Math.cos(t) * Math.sin(a), Math.sin(t)]);
}

/** A flood light without a front faces the middle of the room, level. */
export function defaultFront(at: Vec3, size: Vec3): Vec3 {
  const d: Vec3 = [size[0] / 2 - at[0], size[1] / 2 - at[1], 0];
  const n = Math.hypot(d[0], d[1]);
  return n < EPS ? [1, 0, 0] : tidy([d[0] / n, d[1] / n, 0]);
}

/** A camera keeps its aim when it moves: one without `facing` takes the aim toward the middle of the room, once. */
export function holdAim(o: Block, size: Vec3): void {
  if (o.kind !== "camera" || o.facing) return;
  o.facing = defaultFront([o.position[0] + o.size[0] / 2, o.position[1] + o.size[1] / 2, 0], size);
}

/** One front per light of a chain. A front that is missing or 0 faces the middle of the room. */
export function fronts(path: Vec3[], facings: Vec3[] | undefined, size: Vec3): Vec3[] {
  return path.map((at, k) => unit(facings?.[k]) ?? defaultFront(at, size));
}

/** A unit vector, or `null` for a vector that is 0 or not a number. */
export function unit(v: Vec3 | undefined): Vec3 | null {
  if (!v || !v.every((c) => Number.isFinite(c))) return null;
  const n = Math.hypot(...v);
  return n < EPS ? null : [v[0] / n, v[1] / n, v[2] / n];
}
