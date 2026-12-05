// The magnet of the timeline: a dragged edge stops on a beat, the start of a
// section, the edge of another clip, another cue, the playhead, or an end of the scene.

import { type Editor, span } from "./edit.ts";
import { readText, writeLocal } from "../../../core/prefs.ts";
import type { Cue, Layer } from "../../../core/stage.ts";

const KEY = "stage.magnet";
/** The reach of the magnet, in pixels of the timeline. */
const REACH_PX = 8;

export const magnet = { on: readText(KEY) !== "off" };
const events = new EventTarget();

export function setMagnet(on: boolean): void {
  magnet.on = on;
  writeLocal(KEY, on ? "" : "off");
  events.dispatchEvent(new Event("change"));
}

/** Call `listener` after each change of the magnet, until `signal` aborts. */
export function onMagnet(listener: () => void, signal: AbortSignal): void {
  events.addEventListener("change", listener, { signal });
}

/** The mark nearest to a time, or `null` when no mark is in reach. */
export type Near = (at: number) => number | null;

/** The marks for a drag of `skip`. The clips and the cues of `skip` are not marks: they move with the drag. */
export function marks(editor: Editor, skip: (Layer | Cue)[], now: number, pps: number): Near {
  const d = editor.duration;
  const all = [0, d, now, ...editor.music.beats, ...editor.music.sections.map((s) => s.start)];
  for (const other of editor.data.layers) if (!skip.includes(other)) all.push(...span(other, d));
  for (const cue of editor.data.cues ?? []) if (!skip.includes(cue)) all.push(cue.at);
  const reach = REACH_PX / Math.max(pps, 1e-6);
  return (at) => {
    let best: number | null = null;
    let gap = reach;
    for (const mark of all) {
      const g = Math.abs(mark - at);
      if (g < gap) [best, gap] = [mark, g];
    }
    return best;
  };
}

/** The start of a clip of `len` seconds near `start`: the edge that is nearer to a mark wins. */
export function snapStart(near: Near, start: number, len: number): number {
  const a = near(start);
  const b = near(start + len);
  if (a === null && b === null) return start;
  if (b === null || (a !== null && Math.abs(a - start) <= Math.abs(b - start - len))) return a ?? start;
  return b - len;
}
