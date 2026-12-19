import type { Vec3 } from "../../../core/stage.ts";
import { type Pt, round, snap, state } from "./model.ts";
import { liftBy, slide, unproject } from "./iso.ts";

export interface Move {
  start: Pt;
  moved: Vec3[];
  origin: Vec3[];
  plane: Pt[];
  dirty: boolean;
  /** Moves up and down only, as Shift does. */
  lift?: boolean;
  /** Snaps the distance of the move, not each point: a free path keeps its shape. */
  keep?: boolean;
}

/** A move of `moved`, which the drag changes in place, from the pointer at `s`. */
export function moving(moved: Vec3[], s: Pt): Move {
  return { start: s, moved, dirty: false, origin: moved.map((p) => [...p] as Vec3), plane: moved.map((p) => unproject(s[0], s[1], p[2], state.view)) };
}

/** Shift, or a lift handle, moves up and down. Alt turns the snap off. A side view moves across the screen and keeps the depth. */
export function moveTo(drag: Move, s: Pt, event: PointerEvent): void {
  const to = (from: number, by: number): number => (drag.keep === true ? round(from + snap(by, event.altKey)) : snap(from + by, event.altKey));
  for (const [i, p] of drag.moved.entries()) {
    const o = drag.origin[i];
    const plane = drag.plane[i];
    if (!o || !plane) continue;
    if (event.shiftKey || drag.lift === true) {
      p[2] = Math.max(0, to(o[2], liftBy(drag.start, s, o, state.view)));
      continue;
    }
    const lens = state.view.lens;
    if (lens) {
      // A side view keeps the depth: the point moves across the screen.
      const k = lens.depth === 0 ? 1 : 0;
      p[k] = to(o[k], slide(s, o, state.view)[k] - slide(drag.start, o, state.view)[k]);
      continue;
    }
    const [x, y] = unproject(s[0], s[1], o[2], state.view);
    p[0] = to(o[0], x - plane[0]);
    p[1] = to(o[1], y - plane[1]);
  }
}
