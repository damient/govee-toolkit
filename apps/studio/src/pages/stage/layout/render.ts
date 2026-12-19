import type { Block, BlockShape, Vec3 } from "../../../core/stage.ts";
import { type Box, box, project, projectUV } from "./iso.ts";
import { type Handle, type LightHit, type Pt, object, state } from "./model.ts";
import { type Paint, shade } from "./paint.ts";
import { BODY, frontOf } from "./tv.ts";
import { drawLight, drop, parts } from "./lights.ts";
import { liftHandles } from "./lift.ts";
import { drawRound } from "./rounds.ts";
import { type Item, cachedOrder, order } from "./order.ts";
import { partsOf } from "./furniture.ts";

const EPS = 1e-6;

const uv = (u: number, v: number, z: number): Pt => projectUV(u, v, z, state.view);
const inView = (position: Vec3, size: Vec3): Box => box(position, size, state.view.rot);
const cm = (v: number): number => Math.round(v * 100);

function path(ctx: CanvasRenderingContext2D, pts: Pt[]): void {
  ctx.beginPath();
  for (const [i, [x, y]] of pts.entries()) {
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.closePath();
}

export interface Layers {
  /** The colors of the room. With them, the lit view also draws the back walls, except outdoors. */
  room?: Pick<Paint, "floor" | "wallA" | "wallB">;
  /** Draws over the room, under the objects. */
  under?: () => void;
  /** The color of a face of an object, with `k` its shade and `axis` its normal. */
  face?: (color: string, k: number, at: [number, number, number], axis: number) => string;
  /** Draws over the top of an object, `b` in view space. */
  top?: (b: Box, color: string) => void;
  /** Draws over the room, before the handles. */
  over?: () => void;
}

function drawRoom(ctx: CanvasRenderingContext2D, p: Paint, room: Layers["room"]): void {
  const b = inView([0, 0, 0], state.size);
  const face = (pts: Pt[], color: string): void => {
    path(ctx, pts);
    ctx.fillStyle = color;
    ctx.fill();
  };
  const colors = room ?? p;
  face([uv(b.u0, b.v0, 0), uv(b.u1, b.v0, 0), uv(b.u1, b.v1, 0), uv(b.u0, b.v1, 0)], colors.floor);
  if (!state.outdoor && (!state.lit || room)) {
    face([uv(b.u0, b.v0, 0), uv(b.u0, b.v1, 0), uv(b.u0, b.v1, b.z1), uv(b.u0, b.v0, b.z1)], colors.wallA);
    face([uv(b.u0, b.v0, 0), uv(b.u1, b.v0, 0), uv(b.u1, b.v0, b.z1), uv(b.u0, b.v0, b.z1)], colors.wallB);
  }
  if (state.view.flat) {
    // A flat view sees the floor on its edge: one line.
    ctx.strokeStyle = p.muted;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(...uv(b.u0, b.v1, 0));
    ctx.lineTo(...uv(b.u1, b.v1, 0));
    ctx.stroke();
  }
  if (state.lit) return;
  ctx.strokeStyle = p.grid;
  ctx.lineWidth = 1;
  ctx.beginPath();
  const line = (a: Pt, c: Pt): void => {
    ctx.moveTo(...a);
    ctx.lineTo(...c);
  };
  for (let u = Math.ceil(b.u0 * 2) / 2; u <= b.u1 + EPS; u += 0.5) {
    line(uv(u, b.v0, 0), uv(u, b.v1, 0));
    if (!state.outdoor) line(uv(u, b.v0, 0), uv(u, b.v0, b.z1));
  }
  for (let v = Math.ceil(b.v0 * 2) / 2; v <= b.v1 + EPS; v += 0.5) {
    line(uv(b.u0, v, 0), uv(b.u1, v, 0));
    if (!state.outdoor) line(uv(b.u0, v, 0), uv(b.u0, v, b.z1));
  }
  for (let z = 0.5; z <= b.z1 + EPS && !state.outdoor; z += 0.5) {
    line(uv(b.u0, b.v1, z), uv(b.u0, b.v0, z));
    line(uv(b.u0, b.v0, z), uv(b.u1, b.v0, z));
  }
  ctx.stroke();
  drawAxes(ctx);
}

function drawAxes(ctx: CanvasRenderingContext2D): void {
  const { view } = state;
  const o = project([0, 0, 0], view);
  ctx.font = "11px 'IBM Plex Mono', ui-monospace, monospace";
  for (const [end, name, color] of [
    [[0.6, 0, 0], "x", "#e06c75"],
    [[0, 0.6, 0], "y", "#98c379"],
    [[0, 0, 0.6], "z", "#61afef"],
  ] as [Vec3, string, string][]) {
    const e = project(end, view);
    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(...o);
    ctx.lineTo(...e);
    ctx.stroke();
    ctx.fillText(name, e[0] + 4, e[1] + 4);
  }
}

/** The panel of a TV front that faces the viewer, inside a black bezel of 5 cm or less. */
function panel(ctx: CanvasRenderingContext2D, b: Box, front: string, fill: string): void {
  if (front !== "u1" && front !== "v1") return;
  const [a0, a1] = front === "u1" ? [b.v0, b.v1] : [b.u0, b.u1];
  const bezel = Math.min(0.05, (a1 - a0) * 0.08, (b.z1 - b.z0) * 0.12);
  const [s0, s1, z0, z1] = [a0 + bezel, a1 - bezel, b.z0 + bezel, b.z1 - bezel];
  const at = (along: number, z: number): Pt => (front === "u1" ? uv(b.u1, along, z) : uv(along, b.v1, z));
  path(ctx, [at(s0, z0), at(s1, z0), at(s1, z1), at(s0, z1)]);
  ctx.fillStyle = fill;
  ctx.fill();
}

/** The top and the two faces that the viewer sees. */
const corners = (c: Box) => ({
  top: [uv(c.u0, c.v0, c.z1), uv(c.u1, c.v0, c.z1), uv(c.u1, c.v1, c.z1), uv(c.u0, c.v1, c.z1)] as const,
  faceU: [uv(c.u1, c.v0, c.z0), uv(c.u1, c.v1, c.z0), uv(c.u1, c.v1, c.z1), uv(c.u1, c.v0, c.z1)] as const,
  faceV: [uv(c.u0, c.v1, c.z0), uv(c.u1, c.v1, c.z0), uv(c.u1, c.v1, c.z1), uv(c.u0, c.v1, c.z1)] as const,
});

/** A part of a piece of furniture: its color, and the box of the whole piece, which takes the label and the hit. */
interface PartOf {
  color: string;
  shape: BlockShape | undefined;
  wall: number | undefined;
  first: boolean;
  last: boolean;
  whole: Box;
}

function drawBox(ctx: CanvasRenderingContext2D, o: Block, b: Box, ghost: boolean, p: Paint, layers: Layers = {}, part?: PartOf): { id: string; hull: Pt[] } {
  const { top, faceU, faceV } = corners(b);
  const selected = state.selection?.kind === "object" && state.selection.id === o.id;
  ctx.globalAlpha = ghost ? 0.45 : 1;
  ctx.lineWidth = selected ? 2 : 1;
  ctx.strokeStyle = selected ? p.accent : "rgba(0,0,0,0.35)";
  const [mu, mv] = [(b.u0 + b.u1) / 2, (b.v0 + b.v1) / 2];
  if (selected && !ghost && (part?.first ?? true)) drop(ctx, [o.position[0] + o.size[0] / 2, o.position[1] + o.size[1] / 2, o.position[2]], p);
  // A TV: the faces take the color of the body, the front keeps the color of the block.
  const front = frontOf(o);
  const colorOf = (): string => part?.color ?? (front === null ? o.color : BODY);
  const faces = part?.shape ? [] : ([
    [faceU, 0.78, [b.u1, mv, (b.z0 + b.z1) / 2], 0],
    [faceV, 0.62, [mu, b.v1, (b.z0 + b.z1) / 2], 1],
    [top, 1.05, [mu, mv, b.z1], 2],
  ] as const);
  if (part?.shape) {
    const tone = (k: number, at: [number, number, number], axis: number): string => (layers.face ? layers.face(part.color, k, at, axis) : shade(part.color, k));
    drawRound(ctx, part.shape, b, uv, tone(1.05, [mu, mv, b.z1], 2), tone(0.7, [mu, b.v1, (b.z0 + b.z1) / 2], 1), part.wall === undefined ? undefined : { size: part.wall, color: tone(0.4, [mu, mv, b.z0], 2) });
  }
  for (const [pts, k, at, axis] of faces) {
    path(ctx, [...pts]);
    const color = colorOf();
    ctx.fillStyle = layers.face ? layers.face(color, k, [...at], axis) : shade(color, k);
    ctx.fill();
    if (axis === 2) layers.top?.(b, color);
    ctx.stroke();
  }
  if (front !== null) {
    panel(ctx, b, front, layers.face ? layers.face(o.color, front === "u1" ? 0.78 : 0.62, [mu, mv, (b.z0 + b.z1) / 2], front === "u1" ? 0 : 1) : shade(o.color, front === "u1" ? 0.78 : 0.62));
  }
  ctx.globalAlpha = 1;
  const w = part?.whole ?? b;
  const whole = corners(w);
  ctx.font = "11px 'IBM Plex Sans', system-ui, sans-serif";
  const room = Math.abs(whole.top[1][0] - whole.top[3][0]) - 8;
  if (!ghost && !state.lit && (part?.last ?? true) && o.label !== "" && ctx.measureText(o.label).width < room) {
    const [cx, cy] = uv((w.u0 + w.u1) / 2, (w.v0 + w.v1) / 2, w.z1);
    ctx.fillStyle = "rgba(0,0,0,0.7)";
    ctx.textAlign = "center";
    ctx.fillText(o.label, cx, cy + 4);
    ctx.textAlign = "start";
  }
  return { id: o.id, hull: [whole.top[0], whole.top[1], whole.faceU[0], whole.faceU[1], whole.faceV[0], whole.top[3]] };
}

/** One item per box: a piece of furniture gives one item per part. */
function blockItems(o: Block): Item[] {
  const pieces = partsOf(o);
  if (!pieces) return [{ o, b: inView(o.position, o.size) }];
  return pieces.map((q): Item => {
    const item: Item = { o, color: q.color, b: inView(q.position, q.size) };
    if (q.shape) item.shape = q.shape;
    if (q.wall !== undefined) item.wall = q.wall;
    return item;
  });
}

/** Draws the items of the blocks and gives the hit of each block when its last part is drawn, in the order of the view. */
function blockDrawer(ctx: CanvasRenderingContext2D, items: Item[], ghost: boolean, p: Paint, layers: Layers): (item: Item, o: Block) => { id: string; hull: Pt[] } | null {
  const total = new Map<string, number>();
  for (const item of items) if (item.o && item.color !== undefined) total.set(item.o.id, (total.get(item.o.id) ?? 0) + 1);
  const drawn = new Map<string, number>();
  return (item, o) => {
    if (item.color === undefined) return drawBox(ctx, o, item.b, ghost, p, layers);
    const n = (drawn.get(o.id) ?? 0) + 1;
    drawn.set(o.id, n);
    const last = n === total.get(o.id);
    const hit = drawBox(ctx, o, item.b, ghost, p, layers, { color: item.color, shape: item.shape, wall: item.wall, first: n === 1, last, whole: inView(o.position, o.size) });
    return last ? hit : null;
  };
}

/** One handle per side face, on the edge of the top, and one above the top for the height. */
function drawHandles(ctx: CanvasRenderingContext2D, p: Paint): Handle[] {
  const o = state.selection?.kind === "object" ? object(state.selection.id) : undefined;
  // A screen takes its size from its diagonal and its ratio: it has no handle.
  if (!o || o.kind === "screen") return [];
  const [x, y, z] = o.position;
  const [w, d, h] = o.size;
  const top = z + h;
  const faces: { axis: number; side: number; at: Vec3 }[] = [
    { axis: 0, side: -1, at: [x, y + d / 2, top] },
    { axis: 0, side: 1, at: [x + w, y + d / 2, top] },
    { axis: 1, side: -1, at: [x + w / 2, y, top] },
    { axis: 1, side: 1, at: [x + w / 2, y + d, top] },
  ];
  const handles: Handle[] = faces.map((f) => {
    const screen = project(f.at, state.view);
    const next: Vec3 = [...f.at];
    next[f.axis] = (next[f.axis] ?? 0) + 1;
    const far = project(next, state.view);
    return { axis: f.axis, side: f.side, screen, direction: [far[0] - screen[0], far[1] - screen[1]] };
  });
  const center = project([x + w / 2, y + d / 2, top], state.view);
  const lift: Pt = [center[0], center[1] - 26];
  handles.push({ axis: 2, side: 1, screen: lift });
  const text = `${cm(w)} × ${cm(d)} × ${cm(h)} cm`;
  ctx.font = "11px 'IBM Plex Mono', ui-monospace, monospace";
  const width = ctx.measureText(text).width;
  const [tx, ty] = [lift[0] - width / 2, lift[1] - 14];
  ctx.fillStyle = "rgba(0, 0, 0, 0.6)";
  ctx.beginPath();
  ctx.roundRect(tx - 5, ty - 12, width + 10, 17, 4);
  ctx.fill();
  ctx.fillStyle = "#fff";
  ctx.fillText(text, tx, ty);
  ctx.strokeStyle = p.accent;
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(...center);
  ctx.lineTo(...lift);
  ctx.stroke();
  for (const hd of handles) {
    ctx.beginPath();
    if (hd.axis === 2) ctx.arc(hd.screen[0], hd.screen[1], 5.5, 0, Math.PI * 2);
    else ctx.rect(hd.screen[0] - 5, hd.screen[1] - 5, 10, 10);
    ctx.fillStyle = p.accent;
    ctx.fill();
    ctx.strokeStyle = "rgba(0,0,0,0.7)";
    ctx.stroke();
  }
  return handles;
}

export function render(ctx: CanvasRenderingContext2D, width: number, height: number, p: Paint, layers: Layers = {}): void {
  ctx.fillStyle = p.canvas;
  ctx.fillRect(0, 0, width, height);
  drawRoom(ctx, p, layers.room);
  layers.under?.();
  const items: Item[] = [
    // The scene view shows the room without its screen.
    ...state.objects.filter((o) => !state.lit || o.kind !== "screen").flatMap((o) => blockItems(o)),
    ...state.lights.flatMap((l) => parts(l).map((q) => ({ l, part: q.part, b: inView(q.position, q.size) }))),
  ];
  const objects: { id: string; hull: Pt[] }[] = [];
  const lights = new Map<string, LightHit>();
  const block = blockDrawer(ctx, items, false, p, layers);
  for (const item of cachedOrder(items)) {
    const hit = item.o ? block(item, item.o) : null;
    if (hit) objects.push(hit);
    if (item.l) lights.set(item.l.device, drawLight(ctx, item.l, false, item.part, p));
  }
  const d = state.draft;
  if (d) {
    const ghost = blockItems(d);
    const drawGhost = blockDrawer(ctx, ghost, true, p, {});
    for (const i of order(ghost)) {
      const item = ghost[i];
      if (item) drawGhost(item, d);
    }
  }
  if (state.ghost) drawLight(ctx, state.ghost, true, undefined, p);
  layers.over?.();
  const chosen = state.selection?.kind === "light" ? lights.get(state.selection.id) : undefined;
  const handles = [...drawHandles(ctx, p), ...liftHandles(ctx, chosen, p)];
  state.hit = { objects, lights: state.lights.flatMap((l) => lights.get(l.device) ?? []), handles };
}
