// The view turns in steps of 90° about `z`, so every box stays aligned with the axes of the view space (u, v).
// A flat view drops `v`: it shows the side of the room that faces +v.

import type { Pt, View } from "./model.ts";
import type { Vec3 } from "../../../core/stage.ts";

const C = Math.cos(Math.PI / 6);
const S = Math.sin(Math.PI / 6);

export function rotate(x: number, y: number, r: number): Pt {
  switch (r) {
    case 1:
      return [y, -x];
    case 2:
      return [-x, -y];
    case 3:
      return [-y, x];
    default:
      return [x, y];
  }
}

function unrotate(u: number, v: number, r: number): Pt {
  switch (r) {
    case 1:
      return [-v, u];
    case 2:
      return [-u, -v];
    case 3:
      return [v, -u];
    default:
      return [u, v];
  }
}

export function projectUV(u: number, v: number, z: number, view: View): Pt {
  if (view.flat) return [view.ox + u * view.scale, view.oy - z * view.scale];
  return [view.ox + (u - v) * C * view.scale, view.oy + ((u + v) * S - z) * view.scale];
}

export function project([x, y, z]: Vec3, view: View): Pt {
  const [u, v] = rotate(x, y, view.rot);
  return projectUV(u, v, z, view);
}

/** A flat view gives `v` = 0: a drag there moves across the screen, and Shift moves up. */
export function unproject(sx: number, sy: number, z: number, view: View): Pt {
  if (view.flat) return unrotate((sx - view.ox) / view.scale, 0, view.rot);
  const a = (sx - view.ox) / (C * view.scale);
  const b = ((sy - view.oy) / view.scale + z) / S;
  return unrotate((a + b) / 2, (b - a) / 2, view.rot);
}

/** The direction from the room to the viewer, in view space. */
export function viewerUV(view: View): Vec3 {
  return view.flat ? [0, 1, 0] : [1, 1, 1];
}

/** The direction from the room to the viewer, in room space. */
export function toViewer(view: View): Vec3 {
  const [u, v, z] = viewerUV(view);
  return [...unrotate(u, v, view.rot), z];
}

export interface Box {
  u0: number;
  u1: number;
  v0: number;
  v1: number;
  z0: number;
  z1: number;
}

/** The box in view space. A larger u or v is nearer to the viewer. */
export function box(position: Vec3, size: Vec3, r: number): Box {
  const [ua, va] = rotate(position[0], position[1], r);
  const [ub, vb] = rotate(position[0] + size[0], position[1] + size[1], r);
  return {
    u0: Math.min(ua, ub),
    u1: Math.max(ua, ub),
    v0: Math.min(va, vb),
    v1: Math.max(va, vb),
    z0: position[2],
    z1: position[2] + size[2],
  };
}

export function inside([x, y]: Pt, polygon: Pt[]): boolean {
  let hit = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i, i += 1) {
    const [xi, yi] = polygon[i] ?? [0, 0];
    const [xj, yj] = polygon[j] ?? [0, 0];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) hit = !hit;
  }
  return hit;
}

export function distanceToSegment([px, py]: Pt, [ax, ay]: Pt, [bx, by]: Pt): number {
  const dx = bx - ax;
  const dy = by - ay;
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(px - ax - t * dx, py - ay - t * dy);
}

export function fit(view: View, size: Vec3, width: number, height: number): void {
  Object.assign(view, { scale: 1, ox: 0, oy: 0 });
  const corners = [0, size[0]].flatMap((x) => [0, size[1]].flatMap((y) => [0, size[2]].map((z) => project([x, y, z], view))));
  const xs = corners.map((c) => c[0]);
  const ys = corners.map((c) => c[1]);
  const w = Math.max(...xs) - Math.min(...xs);
  const h = Math.max(...ys) - Math.min(...ys);
  view.scale = Math.min(width / w, height / h) * 0.8;
  view.ox = width / 2 - ((Math.min(...xs) + Math.max(...xs)) / 2) * view.scale;
  view.oy = height / 2 - ((Math.min(...ys) + Math.max(...ys)) / 2) * view.scale;
}

export function zoom(view: View, at: Pt, deltaY: number): void {
  const scale = Math.max(20, Math.min(600, view.scale * Math.exp(-deltaY * 0.0015)));
  const k = scale / view.scale;
  view.ox = at[0] - (at[0] - view.ox) * k;
  view.oy = at[1] - (at[1] - view.oy) * k;
  view.scale = scale;
}
