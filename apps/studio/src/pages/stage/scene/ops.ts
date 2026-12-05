// The edits of the keyboard on clips: copy, cut, paste, duplicate and split.

import { type Editor, fades, span } from "./edit.ts";
import { MIN_S, round } from "./fit.ts";
import type { Layer } from "../../../core/stage.ts";
import { copyCue, cutCue, duplicateCue, pasteCue } from "./cue-ops.ts";
import { remove } from "./clips.ts";

/** The copied clip, while Studio stays open. */
let board: Layer | null = null;

function put(editor: Editor, source: Layer, row: string, from: number): void {
  const d = editor.duration;
  const [a, b] = span(source, d);
  const len = Math.min(d, b - a);
  const layer = structuredClone(source);
  layer.id = editor.newId();
  layer.row = row;
  layer.from = round(Math.max(0, Math.min(d - len, from)));
  layer.to = round(layer.from + len);
  editor.data.rows ??= editor.rows();
  editor.data.layers.push(layer);
  editor.selected = layer.id;
  editor.changed("layers");
}

export function copy(editor: Editor): void {
  if (editor.cues) {
    copyCue(editor);
    return;
  }
  const layer = editor.layer();
  if (layer) board = structuredClone(layer);
}

export function cut(editor: Editor): void {
  if (editor.cues) {
    cutCue(editor);
    return;
  }
  copy(editor);
  remove(editor);
}

/** Paste at `at`, on the row of the selected clip, else on the row of the copy. */
export function paste(editor: Editor, at: number): void {
  if (editor.cues) {
    pasteCue(editor, at);
    return;
  }
  if (!board) return;
  const rows = editor.rows();
  const row = editor.layer()?.row ?? (rows.some((r) => r.id === board?.row) ? board.row : rows[0]?.id);
  if (row !== undefined) put(editor, board, row, at);
}

/** A copy of the selected clip just after it, on its row. */
export function duplicate(editor: Editor): void {
  if (editor.cues) {
    duplicateCue(editor);
    return;
  }
  const layer = editor.layer();
  if (layer) put(editor, layer, layer.row, span(layer, editor.duration)[1]);
}

/**
 * Cut at `at` the selected clip, or every clip under `at` when no clip is selected.
 * The cut has no fade: the two parts play as the clip did.
 */
export function split(editor: Editor, at: number): void {
  const d = editor.duration;
  const under = (layer: Layer): boolean => {
    const [a, b] = span(layer, d);
    return at - a >= MIN_S && b - at >= MIN_S;
  };
  const selected = editor.layer();
  const parts = (selected ? [selected] : editor.data.layers).filter((layer) => under(layer));
  if (parts.length === 0) return;
  for (const layer of parts) {
    const [fadeIn, fadeOut] = fades(layer);
    const tail = structuredClone(layer);
    tail.id = editor.newId();
    tail.from = round(at);
    tail.fade = [0, fadeOut];
    layer.to = round(at);
    layer.fade = [fadeIn, 0];
    editor.data.layers.push(tail);
    if (layer === selected) editor.selected = tail.id;
  }
  editor.changed("layers");
}
