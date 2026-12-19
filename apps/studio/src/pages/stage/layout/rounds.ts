import type { BlockShape } from "../../../core/stage.ts";
import type { Box } from "./iso.ts";
import type { Pt } from "./model.ts";

/** Points per turn of an outline. */
const STEPS = 48;

const cross = (o: Pt, a: Pt, b: Pt): number => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);

/** One half of the hull, from the points in order. */
function half(list: Pt[]): Pt[] {
  const out: Pt[] = [];
  for (const p of list) {
    while (out.length >= 2 && cross(out.at(-2) ?? p, out.at(-1) ?? p, p) <= 0) out.pop();
    out.push(p);
  }
  out.pop();
  return out;
}

/** The convex hull, by the monotone chain. The outline of a cylinder or of an ellipsoid on the screen is the hull of its points. */
function hull(points: Pt[]): Pt[] {
  const sorted = [...points];
  sorted.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const back = sorted.map((_, i): Pt => sorted[sorted.length - 1 - i] ?? [0, 0]);
  return [...half(sorted), ...half(back)];
}

function fill(ctx: CanvasRenderingContext2D, pts: Pt[], style: string | CanvasGradient): void {
  ctx.beginPath();
  for (const [i, [x, y]] of pts.entries()) {
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.closePath();
  ctx.fillStyle = style;
  ctx.fill();
  ctx.stroke();
}

const turn = (k: number): number => (k / STEPS) * 2 * Math.PI;

/** The wall of a hollow cylinder: its thickness in metres, and the color of its inside. */
export interface Wall {
  size: number;
  color: string;
}

/** An upright cylinder in the box `b`, in view space: its two faces are ellipses that fill the top and the bottom of the box. A hollow one shows its opening on the top face. */
function cylinder(ctx: CanvasRenderingContext2D, b: Box, uv: (u: number, v: number, z: number) => Pt, face: string, side: string, wall?: Wall): void {
  const [cu, cv, ru, rv] = [(b.u0 + b.u1) / 2, (b.v0 + b.v1) / 2, (b.u1 - b.u0) / 2, (b.v1 - b.v0) / 2];
  const ring = (z: number, inset = 0): Pt[] => Array.from({ length: STEPS }, (_, k) => uv(cu + (ru - inset) * Math.cos(turn(k)), cv + (rv - inset) * Math.sin(turn(k)), z));
  const top = ring(b.z1);
  fill(ctx, hull([...ring(b.z0), ...top]), side);
  fill(ctx, top, face);
  if (wall && wall.size < Math.min(ru, rv)) fill(ctx, ring(b.z1, wall.size), wall.color);
}

/** An ellipsoid in the box `b`. The light comes from above: the top is the bright side. */
function sphere(ctx: CanvasRenderingContext2D, b: Box, uv: (u: number, v: number, z: number) => Pt, light: string, dark: string): void {
  const [cu, cv, cz] = [(b.u0 + b.u1) / 2, (b.v0 + b.v1) / 2, (b.z0 + b.z1) / 2];
  const [ru, rv, rz] = [(b.u1 - b.u0) / 2, (b.v1 - b.v0) / 2, (b.z1 - b.z0) / 2];
  const points: Pt[] = [];
  for (let i = 1; i < STEPS / 2; i += 1) {
    const lat = (i / (STEPS / 2)) * Math.PI;
    for (let k = 0; k < STEPS; k += 1) points.push(uv(cu + ru * Math.sin(lat) * Math.cos(turn(k)), cv + rv * Math.sin(lat) * Math.sin(turn(k)), cz + rz * Math.cos(lat)));
  }
  const outline = hull(points);
  const [x, y] = uv(cu, cv, cz);
  const reach = Math.max(...outline.map(([px, py]) => Math.hypot(px - x, py - y)));
  const glow = ctx.createRadialGradient(x - reach * 0.3, y - reach * 0.4, reach * 0.1, x, y, reach);
  glow.addColorStop(0, light);
  glow.addColorStop(1, dark);
  fill(ctx, outline, glow);
}

/** `top` is the color of what faces up, `side` the color of what faces the viewer. */
export function drawRound(ctx: CanvasRenderingContext2D, shape: BlockShape, b: Box, uv: (u: number, v: number, z: number) => Pt, top: string, side: string, wall?: Wall): void {
  if (shape === "cylinder") cylinder(ctx, b, uv, top, side, wall);
  else sphere(ctx, b, uv, top, side);
}
