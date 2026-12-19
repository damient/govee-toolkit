// A chain of flood lights: `path` holds one joint per light, and a cable of at most `spacing` metres joins two neighbours.
// A joint moves on its own, inside the reach of its neighbours.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { type LightHit, NOWHERE, type Pt, SHORT, SNAP, changed, checkpoint, device, label, round, snap, state } from "./model.ts";
import { type Paint, colorOf } from "./paint.ts";
import { project, toViewer, unproject } from "./iso.ts";
import { add, cross } from "./strip.ts";
import { fronts } from "./angles.ts";

/** A size to draw at, not a measurement. */
const FACE = { width: 0.24, height: 0.16, min: 16 };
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
export const faceHeight = (): number => Math.max(FACE.min, FACE.height * state.view.scale);

/** Shift, or a lift handle, moves up and down. Alt turns the snap off. A place out of reach of a neighbour is refused. */
export function jointTo(d: Joint, s: Pt, start: Pt, event: PointerEvent): void {
  const chain = chainOf(d.target.device);
  const o = d.origin[d.index];
  if (!chain || !o) return;
  const p: Vec3 = [...o];
  if (event.shiftKey || d.lift === true) {
    p[2] = Math.max(0, snap(o[2] + (start[1] - s[1]) / state.view.scale, event.altKey));
  } else {
    const [x, y] = unproject(s[0], s[1], o[2], state.view);
    p[0] = snap(o[0] + x - d.plane[0], event.altKey);
    p[1] = snap(o[1] + y - d.plane[1], event.altKey);
  }
  const path = d.origin.map((q, i): Vec3 => (i === d.index ? p : q));
  if (!valid(path, chain.units, chain.spacing)) return;
  if (!d.dirty) {
    checkpoint();
    d.dirty = true;
  }
  d.target.path = path;
  changed({ save: false });
}

function glow(ctx: CanvasRenderingContext2D, [x, y]: Pt, id: string, radius: number): void {
  const g = ctx.createRadialGradient(x, y, 0, x, y, radius);
  g.addColorStop(0, colorOf(id, 0.5));
  g.addColorStop(1, "hsla(0, 0%, 0%, 0)");
  ctx.fillStyle = g;
  ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
}

/** The case of a light behind its face, in metres. */
const DEPTH = 0.06;
/** The case of a light, dark. Its face takes the color of the light. */
const CASE = "rgb(44, 46, 53)";

/**
 * The faces of the case that the viewer sees, as points on the screen. The face at `center` is square to `front`, its bottom edge level.
 * A face shows when its outward normal points to the viewer.
 */
function caseOf(center: Vec3, front: Vec3): { pts: Pt[]; lit: boolean }[] {
  const level = Math.hypot(front[0], front[1]) < 1e-6;
  const w = level ? ([1, 0, 0] as Vec3) : unitOf(cross([0, 0, 1], front));
  const h = cross(front, w);
  const half = [Math.max(FACE.width, (FACE.min * 1.5) / state.view.scale) / 2, Math.max(FACE.height, FACE.min / state.view.scale) / 2, Math.max(DEPTH, 6 / state.view.scale) / 2];
  const [hw = 0, hh = 0, hd = 0] = half;
  const middle = add(center, front, -hd);
  const back: Vec3 = [-front[0], -front[1], -front[2]];
  const sides: [Vec3, number, Vec3, number, Vec3, number, boolean][] = [
    [front, hd, w, hw, h, hh, true],
    [back, hd, h, hh, w, hw, false],
    [w, hw, h, hh, front, hd, false],
    [[-w[0], -w[1], -w[2]], hw, front, hd, h, hh, false],
    [h, hh, front, hd, w, hw, false],
    [[-h[0], -h[1], -h[2]], hh, w, hw, front, hd, false],
  ];
  const eye = toViewer(state.view);
  return sides.flatMap(([n, dn, u, du, v, dv, lit]) => {
    if (n[0] * eye[0] + n[1] * eye[1] + n[2] * eye[2] < 1e-6) return [];
    const pts = [
      [-1, -1],
      [1, -1],
      [1, 1],
      [-1, 1],
    ].map(([a = 0, b = 0]) => project(add(add(add(middle, n, dn), u, a * du), v, b * dv), state.view));
    return [{ pts, lit }];
  });
}

const unitOf = (v: Vec3): Vec3 => {
  const n = Math.hypot(...v) || 1;
  return [v[0] / n, v[1] / n, v[2] / n];
};

/** The middle of the face of a light that stands on `joint`. */
export function centerOf(joint: Vec3): Vec3 {
  return [joint[0], joint[1], joint[2] + Math.max(FACE.height, FACE.min / state.view.scale) / 2];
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

/** Light `part` and the cable to the light before it, or every light when `part` is undefined. Numbered from the controller. */
export function drawFlood(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, part: number | undefined, p: Paint): LightHit {
  const path = l.path ?? [];
  const front = fronts(path, l.facings, state.size);
  const centers = path.map((pt) => centerOf(pt));
  const screen = centers.map((pt) => project(pt, state.view));
  const drawn = part === undefined ? screen.map((_, i) => i) : [part];
  for (const i of drawn) {
    const [at, center, f] = [screen[i], centers[i], front[i]];
    if (!at || !center || !f) continue;
    const before = screen[i - 1];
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
    const faces = caseOf(center, f);
    const corners = faces.flatMap((q) => q.pts);
    if (faces.some((q) => q.lit)) glow(ctx, project(add(center, f, 0.15), state.view), l.device, Math.max(FACE.min * 1.5, FACE.width * state.view.scale));
    ctx.lineJoin = "round";
    for (const { pts, lit } of faces) {
      ctx.beginPath();
      for (const c of pts) ctx.lineTo(...c);
      ctx.closePath();
      ctx.fillStyle = lit ? colorOf(l.device, 0.95) : CASE;
      ctx.fill();
      ctx.lineWidth = selected && lit ? 2.6 : 1.4;
      ctx.strokeStyle = selected && lit ? p.accent : "#000";
      ctx.stroke();
    }
    arrow(ctx, center, f, selected ? p.accent : colorOf(l.device));
    const right = Math.max(...corners.map((c) => c[0]));
    const top = Math.min(...corners.map((c) => c[1]));
    ctx.fillStyle = p.text;
    ctx.font = "10px 'IBM Plex Mono', ui-monospace, monospace";
    ctx.fillText(String(i + 1), right + 3, at[1] + 4);
    if (i === 0) {
      ctx.font = "12px 'IBM Plex Sans', system-ui, sans-serif";
      ctx.fillText(label(l.device), right + 3, top - 4);
    }
  }
  // The pointer takes a light by the center of its face.
  const arrows = centers.map((c, i) => tipOf(c, front[i] ?? [1, 0, 0]).at);
  return { id: l.device, screen, chain: true, arrows };
}
