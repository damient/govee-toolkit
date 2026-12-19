// A chain of flood lights: `path` holds one joint per light, and a cable of at most `spacing` metres joins two neighbours.
// A joint moves on its own, inside the reach of its neighbours.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { type LightHit, NOWHERE, type Pt, SHORT, SNAP, changed, checkpoint, device, label, round, snap, state } from "./model.ts";
import { type Paint, colorOf } from "./paint.ts";
import { liftBy, project, scaleAt, slide, unproject } from "./iso.ts";
import { add } from "./strip.ts";
import { fronts } from "./angles.ts";

/** A size to draw at, not a measurement. */
export const FACE = { width: 0.24, height: 0.16, depth: 0.06 };
/** The gap that a new chain gets, under its spacing. */
const GAP = 1;

const gap = (a: Vec3, b: Vec3): number => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

export function chainOf(id: string): { units: number; spacing: number } | null {
  return device(id)?.chain ?? null;
}

/** A straight row from `start`, along the horizontal axis with the most room. */
export function row(start: Vec3, units: number, spacing: number, size: Vec3): Vec3[] {
  const room: [Vec3, number][] = [
    [[1, 0, 0], size[0] - start[0]],
    [[-1, 0, 0], start[0]],
    [[0, 1, 0], size[1] - start[1]],
    [[0, -1, 0], start[1]],
  ];
  const [dir, space] = room.reduce((best, item) => (item[1] > best[1] ? item : best));
  const step = Math.max(SNAP, Math.min(spacing, GAP, snap(space / Math.max(1, units - 1))));
  return Array.from({ length: units }, (_, i): Vec3 => [
    round(start[0] + dir[0] * step * i),
    round(start[1] + dir[1] * step * i),
    round(start[2]),
  ]);
}

export function valid(path: Vec3[], units: number, spacing: number): boolean {
  if (path.length !== units) return false;
  return path.slice(1).every((p, i) => {
    const prev = path[i];
    return prev !== undefined && gap(prev, p) <= spacing + 1e-6;
  });
}

export interface Joint {
  target: Placed;
  index: number;
  origin: Vec3[];
  plane: Pt;
  dirty: boolean;
  /** Moves up and down only, as Shift does. */
  lift?: boolean;
}

/** The height of the face of a flood light on the screen, in pixels. */
export const faceHeight = (at: Vec3): number => FACE.height * scaleAt(at, state.view);

/** Pixels that the pointer can move in a click. */
const CLICK = 3;

/** Shift, or a lift handle, moves up and down. Alt turns the snap off. In a chain, a place out of reach of a neighbour is
 * refused. A joint of a free path goes anywhere. */
export function jointTo(d: Joint, s: Pt, start: Pt, event: PointerEvent): void {
  const chain = chainOf(d.target.device);
  const o = d.origin[d.index];
  if ((!chain && d.target.free !== true) || !o) return;
  // A click moves the pointer a little: below this, the joint stays, and the click can pick it.
  if (!d.dirty && Math.hypot(s[0] - start[0], s[1] - start[1]) < CLICK) return;
  const p: Vec3 = [...o];
  if (event.shiftKey || d.lift === true) {
    p[2] = Math.max(0, snap(o[2] + liftBy(start, s, o, state.view), event.altKey));
  } else if (state.view.lens) {
    const k = state.view.lens.depth === 0 ? 1 : 0;
    p[k] = snap(o[k] + slide(s, o, state.view)[k] - slide(start, o, state.view)[k], event.altKey);
  } else {
    const [x, y] = unproject(s[0], s[1], o[2], state.view);
    p[0] = snap(o[0] + x - d.plane[0], event.altKey);
    p[1] = snap(o[1] + y - d.plane[1], event.altKey);
  }
  const path = d.origin.map((q, i): Vec3 => (i === d.index ? p : q));
  if (chain && !valid(path, chain.units, chain.spacing)) return;
  if (!d.dirty) {
    checkpoint();
    d.dirty = true;
  }
  d.target.path = path;
  changed({ save: false });
}

/** The middle of the face of a light that stands on `joint`. */
export function centerOf(joint: Vec3): Vec3 {
  return [joint[0], joint[1], joint[2] + FACE.height / 2];
}

/** The tip of the chevron of a light, and its direction on the screen. */
function tipOf(center: Vec3, front: Vec3): { at: Pt; u: Pt } {
  const from = project(center, state.view);
  const to = project(add(center, front, 0.2), state.view);
  const v = [to[0] - from[0], to[1] - from[1]] as const;
  const n = Math.hypot(...v);
  if (n < SHORT) return { at: NOWHERE, u: [0, 0] };
  const u: Pt = [v[0] / n, v[1] / n];
  return { at: [from[0] + u[0] * Math.max(n, 22), from[1] + u[1] * Math.max(n, 22)], u };
}

/** A chevron ahead of the face, on the side that the light shines to. A drag on it aims the light. */
function arrow(ctx: CanvasRenderingContext2D, center: Vec3, front: Vec3, color: string): void {
  const { at, u } = tipOf(center, front);
  if (at === NOWHERE) return;
  ctx.strokeStyle = color;
  ctx.lineWidth = 2.5;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(at[0] - u[0] * 5 - u[1] * 6, at[1] - u[1] * 5 + u[0] * 6);
  ctx.lineTo(...at);
  ctx.lineTo(at[0] - u[0] * 5 + u[1] * 6, at[1] - u[1] * 5 - u[0] * 6);
  ctx.stroke();
}

/** The cables, the numbers from the controller and the chevrons of a chain. The 3D view draws the cases. */
export function drawFlood(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, p: Paint): LightHit {
  const path = l.path ?? [];
  const front = fronts(path, l.facings, state.size);
  const centers = path.map((pt) => centerOf(pt));
  const screen = centers.map((pt) => project(pt, state.view));
  for (const [i, at] of screen.entries()) {
    const [center, f, before] = [centers[i], front[i], screen[i - 1]];
    if (!center || !f) continue;
    const half = (FACE.width * scaleAt(center, state.view)) / 2;
    if (before) {
      ctx.setLineDash([4, 4]);
      ctx.lineWidth = selected ? 2 : 1.4;
      ctx.strokeStyle = selected ? p.accent : p.muted;
      ctx.beginPath();
      ctx.moveTo(...before);
      ctx.lineTo(...at);
      ctx.stroke();
      ctx.setLineDash([]);
    }
    arrow(ctx, center, f, selected ? p.accent : colorOf(l.device));
    ctx.fillStyle = p.text;
    ctx.font = "10px 'IBM Plex Mono', ui-monospace, monospace";
    ctx.fillText(String(i + 1), at[0] + half + 3, at[1] + 4);
    if (i === 0) {
      ctx.font = "12px 'IBM Plex Sans', system-ui, sans-serif";
      ctx.fillText(label(l.device), at[0] + half + 3, at[1] - faceHeight(center) / 2 - 4);
    }
  }
  // The pointer takes a light by the center of its face.
  const arrows = centers.map((c, i) => tipOf(c, front[i] ?? [1, 0, 0]).at);
  return { id: l.device, screen, chain: true, arrows };
}
