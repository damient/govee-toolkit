// A free path comes from photos: its joints keep any spacing and any direction. The moves turn, scale and flip it
// as one rigid shape, and keep it above the floor.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { count, cross, dot, straight } from "./strip.ts";
import { changed, checkpoint, device, light, round, state } from "./model.ts";
import { t } from "../../../core/i18n.ts";

const STEP = (15 * Math.PI) / 180;
const SCALE = 1.1;

const SPIN = "M3 12a9 4.5 0 1 0 9-4.5M14.8 5.2L12 7.5l2.8 2.3";
const TIP = "M12 3a4.5 9 0 1 1-4.5 9M5.2 14.8L7.5 12l2.3 2.8";
const GROW = "M12 5v14M5 12h14";
const SHRINK = "M5 12h14";
export const FLIP = "M4 8h14l-3-3M20 16H6l3 3";
const STRAIGHT = "M4 12h16";

/** The middle of the box around the path. */
function center(path: Vec3[]): Vec3 {
  const c: Vec3 = [0, 0, 0];
  for (const k of [0, 1, 2] as const) {
    const all = path.map((p) => p[k]);
    c[k] = (Math.min(...all) + Math.max(...all)) / 2;
  }
  return c;
}

/** Lifts the path so that its lowest joint is on the floor at least, and rounds each joint to the millimetre. */
function settle(path: Vec3[]): Vec3[] {
  const low = Math.min(...path.map((p) => p[2]));
  const lift = low < 0 ? -low : 0;
  return path.map((p) => [round(p[0]), round(p[1]), round(p[2] + lift)]);
}

/** `v` turned by `angle` radians about the unit axis `k` (Rodrigues). */
function turn(v: Vec3, k: Vec3, angle: number): Vec3 {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const kv = cross(k, v);
  const d = dot(k, v) * (1 - c);
  return [v[0] * c + kv[0] * s + k[0] * d, v[1] * c + kv[1] * s + k[1] * d, v[2] * c + kv[2] * s + k[2] * d];
}

/** The horizontal axis square to the line from the first joint to the last one. */
function across(path: Vec3[]): Vec3 {
  const [a, b] = [path[0], path.at(-1)];
  const [dx, dy] = a && b ? [b[0] - a[0], b[1] - a[1]] : [0, 0];
  const n = Math.hypot(dx, dy);
  return n < 1e-6 ? [1, 0, 0] : [dy / n, -dx / n, 0];
}

/** A turn of 15° about the vertical axis, or about a horizontal axis, through the middle of the path. */
function turnFree(path: Vec3[], vertical: boolean): Vec3[] {
  const c = center(path);
  const axis: Vec3 = vertical ? across(path) : [0, 0, 1];
  return settle(path.map((p) => turn([p[0] - c[0], p[1] - c[1], p[2] - c[2]], axis, STEP)).map((v) => [v[0] + c[0], v[1] + c[1], v[2] + c[2]]));
}

function scaleFree(path: Vec3[], k: number): Vec3[] {
  const c = center(path);
  return settle(path.map((p) => [c[0] + (p[0] - c[0]) * k, c[1] + (p[1] - c[1]) * k, c[2] + (p[2] - c[2]) * k]));
}

/** Metres along the joints. */
export function lengthOf(path: Vec3[]): number {
  let sum = 0;
  for (let k = 1; k < path.length; k += 1) {
    const [a, b] = [path[k - 1], path[k]];
    if (a && b) sum += Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
  }
  return sum;
}

/** Back on the grid: a straight chain from the first joint, of the known length or of the length of the path. */
function unfree(l: Placed): void {
  const path = l.path ?? [];
  const start = path[0];
  if (!start) return;
  const length = device(l.device)?.length ?? lengthOf(path);
  l.path = straight(start, count(length), state.size);
  delete l.free;
  delete l.along;
}

/** Takes joint `index` out of the free path of light `id`. A path keeps two joints at least. */
export function dropJoint(id: string, index: number): void {
  const l = light(id);
  if (l?.free !== true || !l.path || l.path.length <= 2 || index < 0 || index >= l.path.length) return;
  checkpoint();
  l.path = l.path.filter((_, i) => i !== index);
  if (l.along) l.along = l.along.filter((_, i) => i !== index);
  state.joint = null;
  changed();
}

/** Puts the first LED at the other end: the joints and their places along the light turn around. */
export function flip(l: Placed): void {
  l.path?.reverse();
  const along = l.along;
  if (along) l.along = along.map((_, i) => Math.round((1 - (along[along.length - 1 - i] ?? 0)) * 1e4) / 1e4);
}

type Act = (d: string, text: string, run: () => void) => HTMLButtonElement;

/** The moves of a free path. A light of known length keeps its size: only a light of unknown length scales. */
export function freeMoves(l: Placed, act: Act): HTMLButtonElement[] {
  const edit = (change: (path: Vec3[]) => Vec3[]) => (): void => {
    if (l.path) l.path = change(l.path);
  };
  const buttons = [act(SPIN, t("stage.free.turn"), edit((p) => turnFree(p, false))), act(TIP, t("stage.free.tip"), edit((p) => turnFree(p, true)))];
  if ((device(l.device)?.length ?? null) === null) {
    buttons.push(act(GROW, t("stage.free.grow"), edit((p) => scaleFree(p, SCALE))), act(SHRINK, t("stage.free.shrink"), edit((p) => scaleFree(p, 1 / SCALE))));
  }
  buttons.push(
    act(FLIP, t("stage.free.flip"), () => {
      flip(l);
    }),
    act(STRAIGHT, t("stage.free.straight"), () => {
      unfree(l);
    }),
  );
  return buttons;
}
