// The iso view turns in steps of 90° about `z`. `project` gives the place of a point on the screen, as a camera that looks
// from +u, +v, +z sees it. The 3D view uses the same map (`space/aim.ts`).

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

export function project([x, y, z]: Vec3, view: View): Pt {
  const [u, v] = rotate(x, y, view.rot);
  return [view.ox + (v - u) * C * view.scale, view.oy + ((u + v) * S - z) * view.scale];
}

export function unproject(sx: number, sy: number, z: number, view: View): Pt {
  const a = (sx - view.ox) / (C * view.scale);
  const b = ((sy - view.oy) / view.scale + z) / S;
  return unrotate((b - a) / 2, (a + b) / 2, view.rot);
}

/** The direction from the room to the viewer, in room space. */
export function toViewer(view: View): Vec3 {
  return [...unrotate(1, 1, view.rot), 1];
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
