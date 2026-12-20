// The overlay of a light in the iso view: its name, its chevron, the joints of a strip, and the targets of the pointer.
// The 3D view draws the bodies (`bodies.ts`).

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { LAMP, base, orientation } from "./lamp.ts";
import { type LightHit, NOWHERE, type Pt, SHORT, label, marked, points, shape, state } from "./model.ts";
import { type Paint, colorOf } from "./paint.ts";
import { add } from "./strip.ts";
import { project } from "./iso.ts";
import { drawFlood } from "./flood.ts";
import { bodiesOf, hull } from "./bodies.ts";

export function drop(ctx: CanvasRenderingContext2D, pt: Vec3, p: Paint): void {
  if (pt[2] <= 0) return;
  const top = project(pt, state.view);
  const floor = project([pt[0], pt[1], 0], state.view);
  ctx.setLineDash([3, 3]);
  ctx.strokeStyle = p.muted;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(...top);
  ctx.lineTo(...floor);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.beginPath();
  ctx.ellipse(floor[0], floor[1], 6, 3, 0, 0, Math.PI * 2);
  ctx.stroke();
}

function caption(ctx: CanvasRenderingContext2D, id: string, [x, y]: Pt, p: Paint): void {
  ctx.fillStyle = p.text;
  ctx.font = "12px 'IBM Plex Sans', system-ui, sans-serif";
  ctx.fillText(label(id), x, y);
}

/** The chevron sits on the base plane, beyond the side that `facing` names. Answers its tip, which a drag takes to aim the lamp. */
function chevron(ctx: CanvasRenderingContext2D, l: Placed, center: Vec3, facing: Vec3, color: string): Pt {
  const from = project(center, state.view);
  const to = project(add(center, facing, LAMP.radius + 0.1), state.view);
  const v = [to[0] - from[0], to[1] - from[1]] as const;
  const n = Math.hypot(...v);
  if (n < SHORT) return NOWHERE;
  const u = [v[0] / n, v[1] / n] as const;
  const at: Pt = [from[0] + u[0] * Math.max(n, 24), from[1] + u[1] * Math.max(n, 24)];
  ctx.strokeStyle = color === "" ? colorOf(l.device) : color;
  ctx.lineWidth = 3;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(at[0] - u[0] * 6 - u[1] * 7, at[1] - u[1] * 6 + u[0] * 7);
  ctx.lineTo(...at);
  ctx.lineTo(at[0] - u[0] * 6 + u[1] * 7, at[1] - u[1] * 6 - u[0] * 7);
  ctx.stroke();
  return at;
}

/** The box on the screen around the body of a light, at least `min` pixels on each side. */
function frame(l: Placed, min: number): [number, number, number, number] {
  const pts = bodiesOf(l).flatMap((b) => hull(b)).map((v) => project(v, state.view));
  const xs = pts.map((c) => c[0]);
  const ys = pts.map((c) => c[1]);
  const [cx, cy] = [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2];
  const [hw, hh] = [Math.max(min, Math.max(...xs) - Math.min(...xs)) / 2, Math.max(min, Math.max(...ys) - Math.min(...ys)) / 2];
  return [cx - hw, cy - hh, cx + hw, cy + hh];
}

/** A bulb, a lamp or a light with no shape: a box that takes the pointer, and the name beside it. */
function drawBody(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, p: Paint): LightHit {
  const position = l.position ?? [0, 0, 0];
  const box = frame(l, 16);
  if (selected) {
    drop(ctx, position, p);
    ctx.strokeStyle = p.accent;
    ctx.lineWidth = 1.5;
    ctx.strokeRect(box[0] - 3, box[1] - 3, box[2] - box[0] + 6, box[3] - box[1] + 6);
  }
  const turn = shape(l.device) === "lamp" ? orientation(l) : null;
  const tip = turn ? chevron(ctx, l, base(l, turn.up), turn.facing, selected ? p.accent : "") : null;
  caption(ctx, l.device, [box[2] + 4, box[1] + 10], p);
  return { id: l.device, screen: [project(position, state.view)], box, ...(tip ? { arrows: [tip] } : {}) };
}

/** The joints of a strip: joint 0 carries the start mark and the name. */
function drawStrip(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, p: Paint): LightHit {
  const pts = points(l);
  const screen = pts.map((pt) => project(pt, state.view));
  const [first, last] = [pts[0], pts.at(-1)];
  if (selected && first) drop(ctx, first, p);
  if (selected && last) drop(ctx, last, p);
  if (selected) {
    ctx.lineWidth = 3;
    ctx.strokeStyle = p.accent;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    for (const s of screen) ctx.lineTo(...s);
    ctx.stroke();
  }
  const picked = state.joint?.id === l.device ? state.joint.index : -1;
  for (const [i, s] of screen.entries()) {
    ctx.beginPath();
    ctx.arc(s[0], s[1], i === 0 ? 4.5 : selected ? 3.5 : 2, 0, Math.PI * 2);
    ctx.fillStyle = i === 0 ? "#fff" : "rgba(0,0,0,0.7)";
    ctx.fill();
    if (i !== picked) continue;
    ctx.beginPath();
    ctx.arc(s[0], s[1], 7, 0, Math.PI * 2);
    ctx.strokeStyle = p.accent;
    ctx.lineWidth = 2;
    ctx.stroke();
  }
  const start = screen[0];
  if (start) {
    ctx.fillStyle = p.text;
    ctx.font = "10px 'IBM Plex Mono', ui-monospace, monospace";
    ctx.fillText("1", start[0] - 12, start[1] - 6);
    caption(ctx, l.device, [start[0] + 10, start[1] - 10], p);
  }
  // The joints of a free path do not bend. Once the light is selected, a drag on a joint moves that joint alone.
  return { id: l.device, screen, strip: l.free !== true, free: l.free === true && selected };
}

/** The lit view shows the pixels and no name: the light keeps its hit target. */
function hitOnly(l: Placed): LightHit {
  return { id: l.device, screen: (l.path ?? [l.position ?? [0, 0, 0]]).map((pt) => project(pt, state.view)) };
}

export function drawLight(ctx: CanvasRenderingContext2D, l: Placed, p: Paint): LightHit {
  if (state.lit) return hitOnly(l);
  const selected = marked({ kind: "light", id: l.device });
  if (l.path && shape(l.device) === "flood") return drawFlood(ctx, l, selected, p);
  if (l.path) return drawStrip(ctx, l, selected, p);
  return drawBody(ctx, l, selected, p);
}

/** The path that the user draws, over everything else: a thick line with a dark edge, so that it stands out on a
 * block, and a white dot with a dark ring on each joint. */
export function drawPath(ctx: CanvasRenderingContext2D, p: Paint): void {
  const path = state.ghost?.free === true ? state.ghost.path : state.drawing?.path;
  if (!path || path.length === 0) return;
  const screen = path.map((pt) => project(pt, state.view));
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const [width, color] of [[7, "rgba(0,0,0,0.75)"], [4, p.accent]] as const) {
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.beginPath();
    for (const s of screen) ctx.lineTo(...s);
    ctx.stroke();
  }
  // The last point of the ghost follows the pointer: it is not a joint.
  const joints = state.drawing?.path.length ?? 0;
  for (const s of screen.slice(0, joints)) {
    ctx.beginPath();
    ctx.arc(s[0], s[1], 5.5, 0, Math.PI * 2);
    ctx.fillStyle = "#fff";
    ctx.fill();
    ctx.lineWidth = 2;
    ctx.strokeStyle = "rgba(0,0,0,0.8)";
    ctx.stroke();
  }
}
