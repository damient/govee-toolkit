// A strip drawn by hand: each click adds a straight line from the last joint. The drawing stops at the length of the
// light, or when the user ends it. The LEDs spread over the part that the user drew.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { changed, checkpoint, device, light, round, select, state } from "./model.ts";
import { lengthOf } from "./free.ts";
import { lightOff, lightUp } from "./trace/api.ts";

/** The white mark on the real light, every this many LEDs, while the user draws. */
const MARK_EVERY = 20;

export interface Drawing {
  id: string;
  path: Vec3[];
  /** The placement before the drawing, put back when the drawing ends with less than one line. */
  before: Placed | null;
  /** Metres between two marks on the real light, once the light answers with its LED count. */
  gap: number | null;
}

const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

/** The length of the light, or `null` when the catalog does not know it. */
const lengthFor = (id: string): number | null => device(id)?.length ?? null;

/** Starts a drawing of light `id`. The light shows its rainbow with marks, so that the user can follow the cable. */
export function startDrawing(id: string, first?: Vec3): void {
  const before = light(id);
  const drawing: Drawing = { id, path: first ? [first] : [], before: before ? structuredClone(before) : null, gap: null };
  state.drawing = drawing;
  Object.assign(state, { tool: "draw", placing: null, ghost: null });
  select({ kind: "light", id });
  const length = lengthFor(id);
  lightUp(id, MARK_EVERY).then(
    (lit) => {
      if (state.drawing !== drawing || lit.leds === null || length === null) return;
      drawing.gap = (length / lit.leds) * MARK_EVERY;
      show();
    },
    () => {
      // The drawing works without the marks on the light.
    },
  );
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
  const { point, full } = within(d.path, p, lengthFor(d.id));
  d.path.push(point);
  if (full) endDrawing();
  else show();
}

export function drawHover(p: Vec3): void {
  const d = state.drawing;
  if (!d || d.path.length === 0) return;
  show(within(d.path, p, lengthFor(d.id)).point);
}

export function undoPoint(): void {
  state.drawing?.path.pop();
  show();
}

/** Ends the drawing: a path of one line or more becomes the free path of the light. `dark` false keeps the light lit, for a trace from a photo next. */
export function endDrawing(dark = true): void {
  const d = state.drawing;
  if (!d) return;
  Object.assign(state, { drawing: null, ghost: null, tool: "select" });
  if (dark) void lightOff();
  if (d.path.length > 1) {
    checkpoint();
    state.lights = state.lights.filter((l) => l.device !== d.id);
    state.lights.push({ device: d.id, path: d.path, free: true });
  } else if (!d.before) {
    state.lights = state.lights.filter((l) => l.device !== d.id);
  }
  select({ kind: "light", id: d.id });
  changed();
}

/** Metres drawn, the length of the light, and the marks of the real light that the drawing passed. */
export function drawn(): { done: number; length: number | null; marks: number | null } | null {
  const d = state.drawing;
  if (!d) return null;
  const done = lengthOf(d.path);
  return { done, length: lengthFor(d.id), marks: d.gap === null ? null : Math.floor(done / d.gap) };
}
