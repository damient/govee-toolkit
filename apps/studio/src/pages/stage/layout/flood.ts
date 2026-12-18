// A chain of flood lights: `path` holds one joint per light, and a cable of at most `spacing` metres joins two neighbours.
// A joint moves on its own, inside the reach of its neighbours.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { type LightHit, type Pt, SNAP, changed, checkpoint, device, label, round, snap, state } from "./model.ts";
import { type Paint, colorOf } from "./paint.ts";
import { project, unproject } from "./iso.ts";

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
}

/** Shift moves up and down. Alt turns the snap off. A place out of reach of a neighbour is refused. */
export function jointTo(d: Joint, s: Pt, start: Pt, event: PointerEvent): void {
  const chain = chainOf(d.target.device);
  const o = d.origin[d.index];
  if (!chain || !o) return;
  const p: Vec3 = [...o];
  if (event.shiftKey) {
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

/** Light `part` and the cable to the light before it, or every light when `part` is undefined. Numbered from the controller. */
export function drawFlood(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, part: number | undefined, p: Paint): LightHit {
  const screen = (l.path ?? []).map((pt) => project(pt, state.view));
  const w = Math.max(FACE.min * 1.5, FACE.width * state.view.scale);
  const h = Math.max(FACE.min, FACE.height * state.view.scale);
  const drawn = part === undefined ? screen.map((_, i) => i) : [part];
  for (const i of drawn) {
    const at = screen[i];
    if (!at) continue;
    const [x, y] = at;
    const before = screen[i - 1];
    if (before) {
      ctx.setLineDash([4, 4]);
      ctx.lineWidth = selected ? 2 : 1.4;
      ctx.strokeStyle = selected ? p.accent : p.muted;
      ctx.beginPath();
      ctx.moveTo(...before);
      ctx.lineTo(x, y);
      ctx.stroke();
      ctx.setLineDash([]);
    }
    glow(ctx, [x, y - h / 2], l.device, w);
    ctx.beginPath();
    ctx.roundRect(x - w / 2, y - h, w, h, 3);
    ctx.fillStyle = colorOf(l.device, 0.9);
    ctx.fill();
    ctx.lineWidth = selected ? 2.6 : 1.6;
    ctx.strokeStyle = selected ? p.accent : "rgba(0,0,0,0.75)";
    ctx.stroke();
    ctx.fillStyle = p.text;
    ctx.font = "10px 'IBM Plex Mono', ui-monospace, monospace";
    ctx.fillText(String(i + 1), x + w / 2 + 3, y - 2);
    if (i === 0) {
      ctx.font = "12px 'IBM Plex Sans', system-ui, sans-serif";
      ctx.fillText(label(l.device), x + w / 2 + 3, y - h - 4);
    }
  }
  // The pointer takes a light by the center of its face.
  return { id: l.device, screen: screen.map(([x, y]): Pt => [x, y - h / 2]), chain: true };
}
