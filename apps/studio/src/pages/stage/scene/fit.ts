// The place of the clips on a row. Clips can overlap: the row stacks them
// on levels, one level per clip that overlaps another.

import { type Editor, span } from "./edit.ts";
import type { Layer } from "../../../core/stage.ts";

/** The shortest clip, in seconds. */
export const MIN_S = 0.1;
/** Two edges closer than this touch: a drag of one moves the other. */
const TOUCH_S = 0.005;

export const clamp = (v: number, lo: number, hi: number): number => Math.max(lo, Math.min(hi, v));
export const round = (v: number): number => Math.round(v * 100) / 100;

/** The clip of the row of `layer` that ends where `layer` starts (`in`), or that starts where it ends (`out`). */
export function touching(editor: Editor, layer: Layer, side: "in" | "out"): Layer | undefined {
  const d = editor.duration;
  const [from, to] = span(layer, d);
  return editor.data.layers.find((other) => {
    if (other === layer || other.row !== layer.row) return false;
    const [a, b] = span(other, d);
    return side === "in" ? Math.abs(b - from) < TOUCH_S : Math.abs(a - to) < TOUCH_S;
  });
}

/** The level of each clip of `layers`, 0 at the top, and the number of levels. A clip takes the first level that is free at its start. */
export function stack(layers: Layer[], duration: number): { level: Map<string, number>; levels: number } {
  const ends: number[] = [];
  const level = new Map<string, number>();
  const sorted = [...layers];
  sorted.sort((a, b) => span(a, duration)[0] - span(b, duration)[0]);
  for (const layer of sorted) {
    const [from, to] = span(layer, duration);
    let i = ends.findIndex((end) => end <= from + 1e-6);
    if (i < 0) i = ends.length;
    ends[i] = to;
    level.set(layer.id, i);
  }
  return { level, levels: Math.max(1, ends.length) };
}
