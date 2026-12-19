import type { Placed, Vec3 } from "../../../core/stage.ts";
import { LAMP, base, orientation } from "./lamp.ts";
import { type LightHit, NOWHERE, type Pt, SHORT, label, points, shape, state } from "./model.ts";
import { type Paint, colorOf } from "./paint.ts";
import { add } from "./strip.ts";
import { project } from "./iso.ts";
import { drawFlood } from "./flood.ts";

/** The outlines of `src/icons/family/`, in a 24-unit box. `height` is a size to draw at in metres, `min` in pixels. */
const ICONS = {
  bulb: {
    height: 0.2,
    min: 28,
    base: 21.2,
    paths: ["M12 2.8a6.2 6.2 0 0 0-3.6 11.2c.6.5 1 1.2 1 2h5.2c0-.8.4-1.5 1-2A6.2 6.2 0 0 0 12 2.8Z", "M9.4 18.6h5.2", "M10.1 21.2h3.8"],
  },
  lamp: { height: 0.3, min: 36, base: 21.4, paths: ["M6.2 21.4V6.4a3 3 0 0 1 3-3h5.6a3 3 0 0 1 3 3v15Z", "M6.2 18.2h11.6"] },
};
type Icon = keyof typeof ICONS;
/** The height of an icon in metres, as drawn: the painter sorts by it. */
const drawn = (kind: Icon): number => Math.max(ICONS[kind].min / state.view.scale, ICONS[kind].height);
const PATHS: Record<Icon, Path2D[]> = { bulb: ICONS.bulb.paths.map((d) => new Path2D(d)), lamp: ICONS.lamp.paths.map((d) => new Path2D(d)) };

/** A bulb `height` pixels high that stands on `at`. Answers the center of its glass. */
export function drawBulb(ctx: CanvasRenderingContext2D, [x, y]: Pt, height: number, fill: string, line: string): Pt {
  const k = height / 24;
  ctx.save();
  ctx.translate(x - 12 * k, y - ICONS.bulb.base * k);
  ctx.scale(k, k);
  ctx.fillStyle = fill;
  ctx.strokeStyle = line;
  ctx.lineWidth = 1.4;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  for (const [i, path] of PATHS.bulb.entries()) {
    if (i === 0) ctx.fill(path);
    ctx.stroke(path);
  }
  ctx.restore();
  return [x, y - (ICONS.bulb.base - 9) * k];
}

function glow(ctx: CanvasRenderingContext2D, [x, y]: Pt, id: string, radius: number): void {
  const g = ctx.createRadialGradient(x, y, 0, x, y, radius);
  g.addColorStop(0, colorOf(id, 0.5));
  g.addColorStop(1, "hsla(0, 0%, 0%, 0)");
  ctx.fillStyle = g;
  ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
}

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

/** The chevron sits on the base plane, beyond the side that `facing` names. */
/** Answers the tip of the chevron, which a drag takes to aim the lamp. */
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

/** The screen vector of one metre along the world axis `a`. */
function along(from: Vec3, a: Vec3): Pt {
  const to = project(add(from, a), state.view);
  const at = project(from, state.view);
  return [to[0] - at[0], to[1] - at[1]];
}

/** The width of an icon on the screen: square to its axis on the screen, so that the icon stays flat to the viewer. */
function flat(u: number[], size: number): Pt {
  const [ux = 0, uy = 0] = u;
  const n = Math.hypot(ux, uy);
  return n < 1e-6 ? [size, 0] : [(-uy / n) * size, (ux / n) * size];
}

/** An icon stands on its point. A lamp follows its axis on the screen, and faces the viewer whatever its turn. */
function drawIcon(ctx: CanvasRenderingContext2D, l: Placed, kind: Icon, selected: boolean, p: Paint): LightHit {
  const icon = ICONS[kind];
  const position = l.position ?? [0, 0, 0];
  const turn = kind === "lamp" ? orientation(l) : null;
  const up: Vec3 = turn?.up ?? [0, 0, 1];
  const foot = turn ? base(l, up) : position;
  const at = project(foot, state.view);
  const m = drawn(kind) / 24;
  const u = along(foot, up).map((v) => v * m);
  const w = flat(u, state.view.scale * m);
  const [wx, wy] = w;
  const [ux = 0, uy = 0] = u;
  const map = ([x, y]: Pt): Pt => [at[0] + (x - 12) * wx + (icon.base - y) * ux, at[1] + (x - 12) * wy + (icon.base - y) * uy];
  const origin = map([0, 0]);
  if (selected) drop(ctx, position, p);
  glow(ctx, map([12, icon.base * 0.45]), l.device, 20 * m * state.view.scale);
  ctx.save();
  ctx.transform(wx, wy, -ux, -uy, origin[0], origin[1]);
  ctx.lineWidth = selected ? 2.6 : 1.6;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  ctx.fillStyle = colorOf(l.device, 0.9);
  ctx.strokeStyle = selected ? p.accent : "rgba(0,0,0,0.75)";
  for (const [i, path] of PATHS[kind].entries()) {
    if (i === 0) ctx.fill(path);
    ctx.stroke(path);
  }
  ctx.restore();
  const tip = turn ? chevron(ctx, l, foot, turn.facing, selected ? p.accent : "") : null;
  const corners = ([[4, 0], [20, 0], [20, icon.base], [4, icon.base]] as Pt[]).map((c) => map(c));
  const xs = corners.map((c) => c[0]);
  const ys = corners.map((c) => c[1]);
  const box: [number, number, number, number] = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
  caption(ctx, l.device, [box[2] + 4, box[1] + 10], p);
  return { id: l.device, screen: [project(position, state.view)], box, ...(tip ? { arrows: [tip] } : {}) };
}

function drawPoint(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, p: Paint): LightHit {
  const position = l.position ?? [0, 0, 0];
  const at = project(position, state.view);
  if (selected) drop(ctx, position, p);
  glow(ctx, at, l.device, 30);
  ctx.beginPath();
  ctx.arc(at[0], at[1], selected ? 7 : 5, 0, Math.PI * 2);
  ctx.fillStyle = colorOf(l.device);
  ctx.fill();
  ctx.lineWidth = 2;
  ctx.strokeStyle = selected ? p.accent : "rgba(0,0,0,0.6)";
  ctx.stroke();
  caption(ctx, l.device, [at[0] + 10, at[1] - 10], p);
  return { id: l.device, screen: [at] };
}

/** Link `part` of the chain, with the joint at its end. Link 0 also carries the start mark and the caption. */
function drawStrip(ctx: CanvasRenderingContext2D, l: Placed, selected: boolean, part: number | undefined, p: Paint): LightHit {
  const pts = points(l);
  const screen = pts.map((pt) => project(pt, state.view));
  const [k0, k1] = part === undefined ? [0, pts.length - 1] : [part, part + 1];
  const span = screen.slice(k0, k1 + 1);
  const [first, last] = [pts[0], pts.at(-1)];
  if (selected && k0 === 0 && first) drop(ctx, first, p);
  if (selected && k1 === pts.length - 1 && last) drop(ctx, last, p);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  const line = (width: number, color: string): void => {
    ctx.lineWidth = width;
    ctx.strokeStyle = color;
    ctx.beginPath();
    for (const [i, s] of span.entries()) {
      if (i === 0) ctx.moveTo(...s);
      else ctx.lineTo(...s);
    }
    ctx.stroke();
  };
  line(14, colorOf(l.device, 0.18));
  if (selected) line(9, p.accent);
  line(6, colorOf(l.device));
  for (const [j, s] of span.entries()) {
    const i = k0 + j;
    if (j === 0 && i > 0) continue;
    ctx.beginPath();
    ctx.arc(s[0], s[1], i === 0 ? 4.5 : selected ? 3.5 : 2, 0, Math.PI * 2);
    ctx.fillStyle = i === 0 ? "#fff" : "rgba(0,0,0,0.7)";
    ctx.fill();
  }
  const start = screen[0];
  if (k0 === 0 && start) {
    ctx.fillStyle = p.text;
    ctx.font = "10px 'IBM Plex Mono', ui-monospace, monospace";
    ctx.fillText("1", start[0] - 12, start[1] - 6);
    caption(ctx, l.device, [start[0] + 10, start[1] - 10], p);
  }
  return { id: l.device, screen, strip: true };
}

/** The boxes that the painter sorts a light by: one per link of a strip, one for any other light. */
export function parts(l: Placed): { position: Vec3; size: Vec3; part?: number }[] {
  const kind = shape(l.device);
  const pad = 0.02;
  const around = (a: Vec3, b: Vec3): { position: Vec3; size: Vec3 } => ({
    position: [Math.min(a[0], b[0]) - pad, Math.min(a[1], b[1]) - pad, Math.min(a[2], b[2])],
    size: [Math.abs(a[0] - b[0]) + 2 * pad, Math.abs(a[1] - b[1]) + 2 * pad, Math.abs(a[2] - b[2]) + pad],
  });
  if (l.path && kind === "flood") return l.path.map((pt, k) => Object.assign(around(pt, add(pt, [0, 0, 1], 0.2)), { part: k }));
  if (l.path) return l.path.slice(1).map((pt, k) => Object.assign(around(l.path?.[k] ?? pt, pt), { part: k }));
  const position = l.position ?? [0, 0, 0];
  if (kind === "lamp") {
    const { up } = orientation(l);
    const foot = base(l, up);
    const box = around(foot, add(foot, up, Math.max(LAMP.height, drawn("lamp"))));
    for (const i of [0, 1]) {
      if (Math.abs(up[i] ?? 0) > 0.999) continue;
      box.position[i] = (box.position[i] ?? 0) - LAMP.radius;
      box.size[i] = (box.size[i] ?? 0) + 2 * LAMP.radius;
    }
    return [box];
  }
  const height = kind === "bulb" ? drawn("bulb") : 0;
  return [around(position, add(position, [0, 0, 1], height))];
}

/** The lit view draws the pixels in place of the light, and no name: the light keeps its hit target. */
function hitOnly(l: Placed): LightHit {
  return { id: l.device, screen: (l.path ?? [l.position ?? [0, 0, 0]]).map((pt) => project(pt, state.view)) };
}

export function drawLight(ctx: CanvasRenderingContext2D, l: Placed, ghost: boolean, part: number | undefined, p: Paint): LightHit {
  if (state.lit) return hitOnly(l);
  const kind = shape(l.device);
  const selected = !ghost && state.selection?.kind === "light" && state.selection.id === l.device;
  ctx.globalAlpha = ghost ? 0.5 : 1;
  const hit =
    l.path && kind === "flood"
      ? drawFlood(ctx, l, selected, part, p)
      : l.path
    ? drawStrip(ctx, l, selected, part, p)
    : kind === "bulb" || kind === "lamp"
      ? drawIcon(ctx, l, kind, selected, p)
      : drawPoint(ctx, l, selected, p);
  ctx.globalAlpha = 1;
  return hit;
}
