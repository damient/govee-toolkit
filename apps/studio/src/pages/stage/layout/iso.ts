// The iso view turns in steps of 90° about `z`. `project` gives the place of a point on the screen, as a camera that looks
// from +u, +v, +z sees it. The 3D view uses the same map (`space/aim.ts`).

import type { Lens, Pt, View } from "./model.ts";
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

/** The point in clip space through `m`, divided by w. */
function apply(m: number[], [x, y, z]: Vec3): Vec3 {
  const at = (r: number): number => (m[r] ?? 0) * x + (m[r + 4] ?? 0) * y + (m[r + 8] ?? 0) * z + (m[r + 12] ?? 0);
  const w = at(3) || 1e-9;
  return [at(0) / w, at(1) / w, at(2) / w];
}

/** The ray under a point of the screen of a side view: its start on the near plane, and its direction. */
function ray(sx: number, sy: number, lens: Lens): [Vec3, Vec3] {
  const [nx, ny] = [(2 * sx) / lens.width - 1, 1 - (2 * sy) / lens.height];
  const a = apply(lens.inverse, [nx, ny, -1]);
  const b = apply(lens.inverse, [nx, ny, 1]);
  return [a, [b[0] - a[0], b[1] - a[1], b[2] - a[2]]];
}

/** Where the ray meets the plane where coordinate `axis` is `value`. A ray along the plane meets it far away. */
function meet([a, d]: [Vec3, Vec3], axis: 0 | 1 | 2, value: number): Vec3 {
  const t = Math.abs(d[axis]) < 1e-9 ? 1 : (value - a[axis]) / d[axis];
  return [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t];
}

export function project(point: Vec3, view: View): Pt {
  if (view.lens) {
    const [nx, ny] = apply(view.lens.clip, point);
    return [((nx + 1) / 2) * view.lens.width, ((1 - ny) / 2) * view.lens.height];
  }
  const [x, y, z] = point;
  const [u, v] = rotate(x, y, view.rot);
  return [view.ox + (v - u) * C * view.scale, view.oy + ((u + v) * S - z) * view.scale];
}

/** The point at height `z` under a point of the screen. */
export function unproject(sx: number, sy: number, z: number, view: View): Pt {
  if (view.lens) {
    const [x, y] = meet(ray(sx, sy, view.lens), 2, z);
    return [x, y];
  }
  const a = (sx - view.ox) / (C * view.scale);
  const b = ((sy - view.oy) / view.scale + z) / S;
  return unrotate((b - a) / 2, (a + b) / 2, view.rot);
}

/** The ray under a point of the screen, toward the room: its start in front of the room, and its direction. */
export function viewRay(s: Pt, view: View): [Vec3, Vec3] {
  if (view.lens) return ray(s[0], s[1], view.lens);
  const [x0, y0] = unproject(s[0], s[1], 0, view);
  const [x1, y1] = unproject(s[0], s[1], 1, view);
  // The iso view looks down: the start sits high above the room, on the line of the pointer.
  const high = 100;
  return [[x0 + (x1 - x0) * high, y0 + (y1 - y0) * high, high], [x0 - x1, y0 - y1, -1]];
}

/**
 * The point under `s` on the plane that faces the view through `anchor`.
 * The iso view slides on the level of `anchor`, a side view on the plane square to its depth.
 */
export function slide(s: Pt, anchor: Vec3, view: View): Vec3 {
  if (view.lens) return meet(ray(s[0], s[1], view.lens), view.lens.depth, anchor[view.lens.depth]);
  return [...unproject(s[0], s[1], anchor[2], view), anchor[2]];
}

/** Pixels per metre at `at`, up the screen. */
export function scaleAt(at: Vec3, view: View): number {
  if (!view.lens) return view.scale;
  const [a, b] = [project(at, view), project([at[0], at[1], at[2] + 1], view)];
  return Math.max(1, Math.hypot(b[0] - a[0], b[1] - a[1]));
}

/** The rise in metres of a drag from `start` to `s` that lifts `at`. */
export function liftBy(start: Pt, s: Pt, at: Vec3, view: View): number {
  if (view.lens) return slide(s, at, view)[2] - slide(start, at, view)[2];
  return (start[1] - s[1]) / view.scale;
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

/** A side view zooms and pans its screen: the zoom keeps the point under `at`. */
export function zoom(view: View, at: Pt, deltaY: number): void {
  if (view.lens) {
    const { side, lens } = view;
    const k = Math.max(0.3, Math.min(8, side.k * Math.exp(-deltaY * 0.0015)));
    const f = k / side.k;
    const [cx, cy] = [lens.width / 2, lens.height / 2];
    view.side = { k, dx: at[0] - cx - (at[0] - cx - side.dx) * f, dy: at[1] - cy - (at[1] - cy - side.dy) * f };
    return;
  }
  const scale = Math.max(20, Math.min(600, view.scale * Math.exp(-deltaY * 0.0015)));
  const k = scale / view.scale;
  view.ox = at[0] - (at[0] - view.ox) * k;
  view.oy = at[1] - (at[1] - view.oy) * k;
  view.scale = scale;
}

export function pan(view: View, dx: number, dy: number): void {
  if (view.lens) {
    view.side.dx += dx;
    view.side.dy += dy;
    return;
  }
  view.ox += dx;
  view.oy += dy;
}
