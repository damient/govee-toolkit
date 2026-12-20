// A strip drawn by hand: each click adds a straight line from the last joint. In the straight mode, the default, each
// line runs along the width, the depth or the height of the room. The drawing stops at the length of the light, or when
// the user ends it. The LEDs spread over the part that the user drew.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { changed, checkpoint, device, light, round, select, state } from "./model.ts";
import { lengthOf } from "./free.ts";

export interface Drawing {
  id: string;
  path: Vec3[];
  /** The placement before the drawing, put back when the drawing ends with less than one line. */
  before: Placed | null;
  /** The index of the old placement in the lights: it comes back there, so that the room has no change. */
  at: number;
  /** Each line runs along one axis of the room. */
  straight: boolean;
}

/** The mode of the last drawing, for the next one. */
let straight = true;

const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

/** The length of the light, or `null` when the catalog does not know it. */
const lengthFor = (id: string): number | null => device(id)?.length ?? null;

/** Starts a drawing of light `id`. The old placement leaves the view while the user draws. */
export function startDrawing(id: string, first?: Vec3): void {
  const before = light(id);
  const at = state.lights.findIndex((l) => l.device === id);
  state.lights = state.lights.filter((l) => l.device !== id);
  const drawing: Drawing = { id, path: first ? [first] : [], before: before ? structuredClone(before) : null, at, straight };
  state.drawing = drawing;
  Object.assign(state, { tool: "draw", placing: null, ghost: null });
  select({ kind: "light", id });
  show();
}

/** The drawing in the layout: the light with the joints so far, and a ghost line to the pointer. */
function show(pointer?: Vec3): void {
  const d = state.drawing;
  if (!d) return;
  const path = pointer ? [...d.path, pointer] : d.path;
  state.ghost = path.length > 1 ? { device: d.id, path, free: true } : null;
  changed({ save: false });
}

/** `p` on the axis from the last joint that it moves along most, in the straight mode. */
function aligned(d: Drawing, p: Vec3): Vec3 {
  const last = d.path.at(-1);
  if (!d.straight || !last) return p;
  const step = sub(p, last);
  const [x, y, z] = [Math.abs(step[0]), Math.abs(step[1]), Math.abs(step[2])];
  if (x >= y && x >= z) return [p[0], last[1], last[2]];
  if (y >= z) return [last[0], p[1], last[2]];
  return [last[0], last[1], p[2]];
}

/** Sets the mode of the drawing: straight lines along the room, or lines in any direction. */
export function setStraight(on: boolean): void {
  straight = on;
  if (state.drawing) state.drawing.straight = on;
  show();
}

/** `p` shortened so that the path stays within the length of the light. */
function within(path: Vec3[], p: Vec3, length: number | null): { point: Vec3; full: boolean } {
  const last = path.at(-1);
  if (!last || length === null) return { point: p, full: false };
  const left = length - lengthOf(path);
  const d = sub(p, last);
  const gap = Math.hypot(d[0], d[1], d[2]);
  if (gap <= left) return { point: p, full: false };
  const k = Math.max(0, left) / gap;
  return { point: [round(last[0] + d[0] * k), round(last[1] + d[1] * k), round(last[2] + d[2] * k)], full: true };
}

export function drawAt(p: Vec3): void {
  const d = state.drawing;
  if (!d) return;
  const { point, full } = within(d.path, aligned(d, p), lengthFor(d.id));
  d.path.push(point);
  if (full) endDrawing();
  else show();
}

export function drawHover(p: Vec3): void {
  const d = state.drawing;
  if (!d || d.path.length === 0) return;
  show(within(d.path, aligned(d, p), lengthFor(d.id)).point);
}

export function undoPoint(): void {
  state.drawing?.path.pop();
  show();
}

/** Ends the drawing: a path of one line or more becomes the free path of the light. */
export function endDrawing(): void {
  const d = state.drawing;
  if (!d) return;
  Object.assign(state, { drawing: null, ghost: null, tool: "select" });
  // The old placement comes back first: an undo after the drawing gives it back.
  if (d.before) state.lights.splice(d.at < 0 ? state.lights.length : d.at, 0, d.before);
  if (d.path.length > 1) {
    checkpoint();
    const made: Placed = { device: d.id, path: d.path, free: true };
    state.lights = d.before ? state.lights.map((l) => (l.device === d.id ? made : l)) : [...state.lights, made];
  }
  select({ kind: "light", id: d.id });
  changed();
}

/** Metres drawn, and the length of the light. */
export function drawn(): { done: number; length: number | null } | null {
  const d = state.drawing;
  if (!d) return null;
  const done = lengthOf(d.path);
  return { done, length: lengthFor(d.id) };
}
