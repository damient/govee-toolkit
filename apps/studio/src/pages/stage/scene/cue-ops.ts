// The edits of the cues: add, delete, copy, cut, paste and duplicate. Each
// row is one light of the room, and two cues of a light never share a time.

import { clamp } from "../../../core/math.ts";
import type { Cue } from "../../../core/stage.ts";
import { prune } from "./cue-lights.ts";
import type { Editor } from "./edit.ts";
import { round } from "./fit.ts";

/** The shortest time between two cues of one light, in seconds. */
const GAP_S = 0.1;
/** A duplicate goes this many seconds after its source. */
const NEXT_S = 1;

/** The copied cue, while Studio stays open. */
let board: Cue | null = null;

/** No other cue of `row` is nearer to `at` than `GAP_S`. */
function free(editor: Editor, row: string, at: number, skip?: Cue): boolean {
  return editor.cueList().every((other) => other === skip || other.row !== row || Math.abs(other.at - at) >= GAP_S - 1e-6);
}

/** The times that `cue` can take: it stays between the cues before and after it on its row. */
export function bounds(editor: Editor, cue: Cue): [number, number] {
  let low = 0;
  let high = editor.duration;
  for (const other of editor.cueList()) {
    if (other === cue || other.row !== cue.row) continue;
    if (other.at < cue.at) low = Math.max(low, round(other.at + GAP_S));
    else high = Math.min(high, round(other.at - GAP_S));
  }
  return [low, Math.max(low, high)];
}

/** A cue at `at` on the row of a light. A new cue turns the light on, since a cue must set one value at least. */
export function addCue(editor: Editor, row: string, at: number, source?: Cue): void {
  const time = round(clamp(at, [0, editor.duration]));
  if (!free(editor, row, time)) return;
  const cue: Cue = source ? structuredClone(source) : { id: "", row, at: 0, set: { power: true } };
  Object.assign(cue, { id: editor.newId(), row, at: time, only: [row] });
  // A copy from another light keeps the values that this light takes.
  const lights = editor.lights;
  if (source && lights?.ready([row]) === true) cue.set = prune(cue.set, lights.common([row]));
  editor.cueList().push(cue);
  editor.selected = cue.id;
  editor.changed("cues");
}

/**
 * One row per light of `room`, and one light per cue: a cue of several lights becomes one cue per light. Of two cues
 * of a light at one time, the later one in the list stays. A light that is not in the room keeps a row.
 */
export function perLight(editor: Editor, room: [string, string][]): void {
  const kept: Cue[] = [];
  for (const cue of editor.cueList()) {
    for (const light of cue.only ?? room.map(([id]) => id)) {
      const index = kept.findIndex((other) => other.row === light && Math.abs(other.at - cue.at) < GAP_S);
      if (index >= 0) kept.splice(index, 1);
      kept.push({ ...structuredClone(cue), id: "", row: light, only: [light] });
    }
  }
  editor.data.cues = [];
  for (const cue of kept) editor.data.cues.push({ ...cue, id: editor.newId() });
  const rows = room.map(([id, label]) => ({ id, label }));
  for (const cue of kept) if (!rows.some((row) => row.id === cue.row)) rows.push({ id: cue.row, label: cue.row });
  editor.data.rows = rows;
}

export function removeCue(editor: Editor): void {
  const list = editor.cueList();
  const index = list.findIndex((cue) => cue.id === editor.selected);
  if (index < 0) return;
  list.splice(index, 1);
  editor.selected = null;
  editor.changed("cues");
}

export function copyCue(editor: Editor): void {
  const cue = editor.cue();
  if (cue) board = structuredClone(cue);
}

export function cutCue(editor: Editor): void {
  copyCue(editor);
  removeCue(editor);
}

/** The row of a paste: the row of the selection, else the row of the copy while it exists, else the first row. */
export function pasteRow(editor: Editor, selected: string | undefined, copied: string): string | undefined {
  const rows = editor.rows();
  return selected ?? (rows.some((r) => r.id === copied) ? copied : rows[0]?.id);
}

/** Paste at `at`, on the row of the selected cue, else on the row of the copy. */
export function pasteCue(editor: Editor, at: number): void {
  if (!board) return;
  const row = pasteRow(editor, editor.cue()?.row, board.row);
  if (row !== undefined) addCue(editor, row, at, board);
}

export function duplicateCue(editor: Editor): void {
  const cue = editor.cue();
  if (cue) addCue(editor, cue.row, cue.at + NEXT_S, cue);
}
