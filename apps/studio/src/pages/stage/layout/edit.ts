import type { Block, Placed, Vec3 } from "../../../core/stage.ts";
import { AXES, LINK, add, bend } from "./strip.ts";
import { BLOCK, type Handle, type Pt, SNAP, changed, checkpoint, round, snap, state } from "./model.ts";
import { liftBy, project, unproject } from "./iso.ts";

const atLeast = (v: number): number => round(Math.max(SNAP, v));

/** A click gives `size`. A drag gives the footprint and the height of `size`. */
export function footprint(a: Pt, b: Pt, size: Vec3 = BLOCK.size): Pick<Block, "position" | "size"> {
  const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])];
  const [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])];
  const [w, d, h] = size;
  if (x1 - x0 < SNAP && y1 - y0 < SNAP) {
    const x = Math.max(0, Math.min(state.size[0] - w, snap(a[0] - w / 2)));
    const y = Math.max(0, Math.min(state.size[1] - d, snap(a[1] - d / 2)));
    return { position: [round(x), round(y), 0], size: [w, d, h] };
  }
  return { position: [x0, y0, 0], size: [atLeast(x1 - x0), atLeast(y1 - y0), h] };
}

export interface Resize {
  handle: Handle;
  start: Pt;
  target: Block;
  origin: { position: Vec3; size: Vec3 };
  plane: Pt;
}

/** A handle moves one face of the block. The opposite face stays in place. */
export function resize(d: Resize, s: Pt, free: boolean): void {
  const { axis, side } = d.handle;
  const p: Vec3 = [...d.origin.position];
  const size: Vec3 = [...d.origin.size];
  if (axis === 2) {
    size[2] = Math.max(SNAP, snap(size[2] + liftBy(d.start, s, [p[0] + size[0] / 2, p[1] + size[1] / 2, p[2] + size[2]], state.view), free));
  } else {
    const a = axis === 0 ? 0 : 1;
    const delta = unproject(s[0], s[1], p[2] + size[2], state.view)[a] - d.plane[a];
    const end = p[a] + size[a];
    const wall = state.size[a];
    if (side > 0) {
      size[a] = Math.max(SNAP, Math.min(wall, snap(end + delta, free)) - p[a]);
    } else {
      p[a] = Math.max(0, Math.min(end - SNAP, snap(p[a] + delta, free)));
      size[a] = end - p[a];
    }
  }
  d.target.position = [round(p[0]), round(p[1]), round(p[2])];
  d.target.size = [round(size[0]), round(size[1]), round(size[2])];
}

export interface Bend {
  target: Placed;
  /** The link before the joint that the pointer holds. */
  k: number;
  origin: Vec3[];
  dirty: boolean;
}

/** Turn the link at the pivot toward the axis nearest to the pointer on the screen. A bend that takes a joint under the floor is refused. */
export function bendTo(d: Bend, s: Pt): void {
  const pivot = d.origin[d.k];
  if (!pivot) return;
  const from = project(pivot, state.view);
  const want: Pt = [s[0] - from[0], s[1] - from[1]];
  if (Math.hypot(...want) < 8) return;
  let best: Vec3 | null = null;
  let score = -Infinity;
  for (const axis of AXES) {
    const to = project(add(pivot, axis, LINK), state.view);
    const v: Pt = [to[0] - from[0], to[1] - from[1]];
    const cos = (v[0] * want[0] + v[1] * want[1]) / (Math.hypot(...v) * Math.hypot(...want));
    if (cos > score) [best, score] = [axis, cos];
  }
  if (!best) return;
  const path = bend(d.origin, d.k, best);
  if (path.some((p) => p[2] < -1e-6)) return;
  if (!d.dirty) {
    checkpoint();
    d.dirty = true;
  }
  d.target.path = path;
  changed({ save: false });
}
