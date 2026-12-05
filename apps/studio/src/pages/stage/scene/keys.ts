// The keys of the scene editor. Undo, redo and Save are in `save.ts`, and
// the list of the keys in `../shortcuts.ts`.

import { type Clock, toggle } from "./clock.ts";
import { copy, cut, duplicate, paste, split } from "./ops.ts";
import { magnet, setMagnet } from "./snap.ts";
import { type Editor, span } from "./edit.ts";
import type { Timeline } from "./timeline.ts";
import { remove } from "./clips.ts";
import { typing } from "../../../core/dom.ts";

const ZOOM = 1.5;
/** Two marks closer than this are one place for the arrow keys. */
const SAME_S = 0.001;

/** A field or a modal keeps its keys. Space plays from a checkbox or a range, as in the player bar. */
function blocked(event: KeyboardEvent): boolean {
  if (event.key === " ") return typing(event);
  if (document.querySelector("dialog[open]")) return true;
  return event.target instanceof Element && event.target.closest("input, select, textarea, [contenteditable]") !== null;
}

/** The starts and the ends of the clips, the cues and the starts of the sections, in order. */
function edges(editor: Editor): number[] {
  const d = editor.duration;
  const all = [0, d, ...editor.music.sections.map((s) => s.start), ...editor.data.layers.flatMap((l) => span(l, d))];
  for (const cue of editor.data.cues ?? []) all.push(cue.at);
  all.sort((a, b) => a - b);
  return all;
}

function nextEdge(editor: Editor, at: number, forward: boolean): number {
  const all = edges(editor);
  if (forward) return all.find((e) => e > at + SAME_S) ?? editor.duration;
  let before = 0;
  for (const e of all) if (e < at - SAME_S) before = e;
  return before;
}

/** One frame of the analysis of the music, or 0.1 s for a scene with no music. */
const frame = (editor: Editor): number => (editor.music.fps > 0 ? 1 / editor.music.fps : 0.1);

function command(key: string, editor: Editor, line: Timeline): boolean {
  if (key === "c") copy(editor);
  else if (key === "x") cut(editor);
  else if (key === "v") paste(editor, line.time());
  else if (key === "d") duplicate(editor);
  else if (key === "b") split(editor, line.time());
  else if (key === "=" || key === "+") line.zoom(ZOOM);
  else if (key === "-") line.zoom(1 / ZOOM);
  else return false;
  return true;
}

function move(event: KeyboardEvent, editor: Editor, line: Timeline): boolean {
  const at = line.time();
  const step = event.shiftKey ? 1 : frame(editor);
  if (event.key === "ArrowLeft") line.jump(at - step);
  else if (event.key === "ArrowRight") line.jump(at + step);
  else if (event.key === "ArrowUp") line.jump(nextEdge(editor, at, false));
  else if (event.key === "ArrowDown") line.jump(nextEdge(editor, at, true));
  else if (event.key === "Home") line.jump(0);
  else if (event.key === "End") line.jump(editor.duration);
  else return false;
  return true;
}

function plain(event: KeyboardEvent, editor: Editor, clock: Clock, line: Timeline): boolean {
  const key = event.key.toLowerCase();
  if (key === " ") void toggle(clock, editor);
  else if (key === "delete" || key === "backspace") remove(editor);
  else if (key === "escape") editor.select(null);
  else if (key === "n") setMagnet(!magnet.on);
  else if (key === "z" && event.shiftKey) line.fitAll();
  else return move(event, editor, line);
  return true;
}

export function sceneKeys(editor: Editor, clock: Clock, line: Timeline, signal: AbortSignal): void {
  // On `document`: the listener of the player bar on `window` runs after it, and skips a prevented Space.
  document.addEventListener("keydown", (event) => {
    if (blocked(event) || event.altKey) return;
    const done = event.metaKey || event.ctrlKey ? command(event.key.toLowerCase(), editor, line) : plain(event, editor, clock, line);
    if (done) event.preventDefault();
  }, { signal });
}
