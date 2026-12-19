import type { Block, Placed, Vec3 } from "../../../core/stage.ts";
import { type Box, box, project, projectUV } from "./iso.ts";
import { type Handle, type LightHit, type Pt, object, state } from "./model.ts";
import { type Paint, shade } from "./paint.ts";
import { BODY, frontOf } from "./tv.ts";
import { drawLight, drop, parts } from "./lights.ts";
import { liftHandles } from "./lift.ts";

const EPS = 1e-6;

const uv = (u: number, v: number, z: number): Pt => projectUV(u, v, z, state.view);
const inView = (position: Vec3, size: Vec3): Box => box(position, size, state.view.rot);
const cm = (v: number): number => Math.round(v * 100);
const behind = (a: Box, c: Box): boolean => a.u1 <= c.u0 + EPS || a.v1 <= c.v0 + EPS || a.z1 <= c.z0 + EPS;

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

interface Item {
  b: Box;
  o?: Block;
  l?: Placed;
  part?: number | undefined;
}

/** Back to front, as indices of `items`. `behind` is exact for boxes that do not intersect. A pair that intersects, or a cycle, falls back to the depth of the center. */
function order(items: Item[]): number[] {
  const depths = items.map(({ b }) => (state.view.flat ? (b.v0 + b.v1) / 2 : (b.u0 + b.u1 + b.v0 + b.v1) / 2 + (b.z0 + b.z1) / 4));
  const depth = (i: number): number => depths[i] ?? 0;
  const after: number[][] = items.map(() => []);
  const count = items.map(() => 0);
  const get = (i: number): Item => items[i] ?? { b: box([0, 0, 0], [0, 0, 0], 0) };
  for (let i = 0; i < items.length; i += 1) {
    for (let j = i + 1; j < items.length; j += 1) {
      const ij = behind(get(i).b, get(j).b);
      const ji = behind(get(j).b, get(i).b);
      if (ij === ji && ij) continue;
      const first = ij === ji ? (depth(i) <= depth(j) ? i : j) : ij ? i : j;
      const second = first === i ? j : i;
      after[first]?.push(second);
      count[second] = (count[second] ?? 0) + 1;
    }
  }
  const result: number[] = [];
  const done = new Set<number>();
  const ready = items.map((_, i) => i).filter((i) => count[i] === 0);
  while (result.length < items.length) {
    if (ready.length === 0) {
      const rest = items.map((_, i) => i).filter((i) => (count[i] ?? 0) > 0 && !done.has(i));
      rest.sort((a, c) => depth(a) - depth(c));
      const next = rest[0] ?? 0;
      count[next] = 0;
      ready.push(next);
    }
    ready.sort((a, c) => depth(c) - depth(a));
    const i = ready.pop() ?? 0;
    result.push(i);
    done.add(i);
    for (const k of after[i] ?? []) {
      count[k] = (count[k] ?? 1) - 1;
      if (count[k] === 0) ready.push(k);
    }
  }
  return result;
}

const same = (a: Box, b: Box): boolean => a.u0 === b.u0 && a.u1 === b.u1 && a.v0 === b.v0 && a.v1 === b.v1 && a.z0 === b.z0 && a.z1 === b.z1;

/** The last order and the boxes that it sorted: the live view draws the same boxes at each frame, and `order` is quadratic. */
let sorted: { boxes: Box[]; order: number[] } | null = null;

function cachedOrder(items: Item[]): Item[] {
  const boxes = items.map((item) => item.b);
  const kept = sorted;
  const fresh = kept !== null && kept.boxes.length === boxes.length && boxes.every((b, i) => {
    const old = kept.boxes[i];
    return old !== undefined && same(b, old);
  });
  if (!fresh) sorted = { boxes, order: order(items) };
  return (sorted?.order ?? []).flatMap((i) => items[i] ?? []);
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

function drawBox(ctx: CanvasRenderingContext2D, o: Block, b: Box, ghost: boolean, p: Paint, layers: Layers = {}): { id: string; hull: Pt[] } {
  const top = [uv(b.u0, b.v0, b.z1), uv(b.u1, b.v0, b.z1), uv(b.u1, b.v1, b.z1), uv(b.u0, b.v1, b.z1)] as const;
  const faceU = [uv(b.u1, b.v0, b.z0), uv(b.u1, b.v1, b.z0), uv(b.u1, b.v1, b.z1), uv(b.u1, b.v0, b.z1)] as const;
  const faceV = [uv(b.u0, b.v1, b.z0), uv(b.u1, b.v1, b.z0), uv(b.u1, b.v1, b.z1), uv(b.u0, b.v1, b.z1)] as const;
  const selected = state.selection?.kind === "object" && state.selection.id === o.id;
  ctx.globalAlpha = ghost ? 0.45 : 1;
  ctx.lineWidth = selected ? 2 : 1;
  ctx.strokeStyle = selected ? p.accent : "rgba(0,0,0,0.35)";
  const [mu, mv] = [(b.u0 + b.u1) / 2, (b.v0 + b.v1) / 2];
  if (selected && !ghost) drop(ctx, [o.position[0] + o.size[0] / 2, o.position[1] + o.size[1] / 2, o.position[2]], p);
  // A TV: the faces take the color of the body, the front keeps the color of the block.
  const front = frontOf(o);
  const colorOf = (): string => (front === null ? o.color : BODY);
  for (const [pts, k, at, axis] of [
    [faceU, 0.78, [b.u1, mv, (b.z0 + b.z1) / 2], 0],
    [faceV, 0.62, [mu, b.v1, (b.z0 + b.z1) / 2], 1],
    [top, 1.05, [mu, mv, b.z1], 2],
  ] as const) {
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
  ctx.font = "11px 'IBM Plex Sans', system-ui, sans-serif";
  const room = Math.abs(top[1][0] - top[3][0]) - 8;
  if (!ghost && !state.lit && o.label !== "" && ctx.measureText(o.label).width < room) {
    const [cx, cy] = uv((b.u0 + b.u1) / 2, (b.v0 + b.v1) / 2, b.z1);
    ctx.fillStyle = "rgba(0,0,0,0.7)";
    ctx.textAlign = "center";
    ctx.fillText(o.label, cx, cy + 4);
    ctx.textAlign = "start";
  }
  return { id: o.id, hull: [top[0], top[1], faceU[0], faceU[1], faceV[0], top[3]] };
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
    ...state.objects.filter((o) => !state.lit || o.kind !== "screen").map((o) => ({ o, b: inView(o.position, o.size) })),
    ...state.lights.flatMap((l) => parts(l).map((q) => ({ l, part: q.part, b: inView(q.position, q.size) }))),
  ];
  const objects: { id: string; hull: Pt[] }[] = [];
  const lights = new Map<string, LightHit>();
  for (const item of cachedOrder(items)) {
    if (item.o) objects.push(drawBox(ctx, item.o, item.b, false, p, layers));
    else if (item.l) lights.set(item.l.device, drawLight(ctx, item.l, false, item.part, p));
  }
  const d = state.draft;
  if (d) drawBox(ctx, d, inView(d.position, d.size), true, p);
  if (state.ghost) drawLight(ctx, state.ghost, true, undefined, p);
  layers.over?.();
  const chosen = state.selection?.kind === "light" ? lights.get(state.selection.id) : undefined;
  const handles = [...drawHandles(ctx, p), ...liftHandles(ctx, chosen, p)];
  state.hit = { objects, lights: state.lights.flatMap((l) => lights.get(l.device) ?? []), handles };
}
