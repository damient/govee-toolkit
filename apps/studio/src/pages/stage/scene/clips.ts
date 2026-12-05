// The rows of the timeline: one clip per layer. Drag a clip to move it, drag
// an edge to resize it, click the empty part of a row to add an empty clip.
// Alt and a drag moves a copy. Clips can overlap: the row shows them on levels.

import { MIN_S, clamp, round, stack, touching } from "./fit.ts";
import { type Near, magnet, marks, snapStart } from "./snap.ts";
import { type Editor, span } from "./edit.ts";
import type { Layer } from "../../../core/stage.ts";
import { cueRows, markCue } from "./cues.ts";
import { element } from "../../../core/dom.ts";
import { removeCue } from "./cue-ops.ts";
import { hue } from "../layout/model.ts";
import { rowLabel } from "./rows.ts";
import { t } from "../../../core/i18n.ts";

const EDGE_PX = 6;
const NEW_S = 4;
/** The height of a clip and the space under it. `.tl-clip` in `stage.css` has the same height. */
const CLIP_PX = 30;
const LEVEL_PX = 34;
const PAD_PX = 5;

/** The geometry that the timeline gives the rows. */
export interface Scale {
  /** Pixels per second. */
  pps: number;
  /** The time of the playhead, in seconds. */
  now: () => number;
}

/** A clip narrower than this has no padding and no name: the padding would make it wider than its time. */
const NARROW_PX = 24;

function place(node: HTMLElement, layer: Layer, editor: Editor, scale: Scale): void {
  const [from, to] = span(layer, editor.duration);
  const width = Math.max(2, (to - from) * scale.pps);
  node.style.left = `${from * scale.pps}px`;
  node.style.width = `${width}px`;
  node.classList.toggle("narrow", width < NARROW_PX);
}

type Mode = "move" | "in" | "out";

/** The edge between two clips that touch moves both of them. */
function resize(layer: Layer, pair: Layer | undefined, mode: "in" | "out", at: number, editor: Editor): void {
  const d = editor.duration;
  const [from, to] = span(layer, d);
  if (mode === "in") {
    layer.from = round(clamp(at, pair ? span(pair, d)[0] + MIN_S : 0, to - MIN_S));
    if (pair) pair.to = layer.from;
  } else {
    layer.to = round(clamp(at, from + MIN_S, pair ? span(pair, d)[1] - MIN_S : d));
    if (pair) pair.from = layer.to;
  }
}

function slide(layer: Layer, start: number, len: number, editor: Editor): void {
  layer.from = round(clamp(start, 0, editor.duration - len));
  layer.to = round(layer.from + len);
}

/** A copy of `layer` stays at its place, with a new id: the drag moves `layer`. */
function leaveCopy(node: HTMLElement, layer: Layer, editor: Editor): void {
  const copy = structuredClone(layer);
  copy.id = editor.newId();
  editor.data.layers.push(copy);
  const ghost = node.cloneNode(true);
  if (ghost instanceof HTMLElement) {
    ghost.dataset.layer = copy.id;
    ghost.classList.remove("selected");
    node.before(ghost);
  }
}

/** The time of the edge or of the start of a drag at `at`. Cmd or Ctrl during the drag turns the magnet off. */
function stick(near: Near, event: PointerEvent, at: number, len: number | null): number {
  if (!magnet.on || event.metaKey || event.ctrlKey) return at;
  return len === null ? (near(at) ?? at) : snapStart(near, at, len);
}

function drag(node: HTMLElement, layer: Layer, editor: Editor, scale: Scale): void {
  node.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    editor.select(layer.id);
    const box = node.getBoundingClientRect();
    const x = event.clientX - box.left;
    const mode: Mode = x < EDGE_PX ? "in" : x > box.width - EDGE_PX ? "out" : "move";
    const [from, to] = span(layer, editor.duration);
    const pair = mode === "move" ? undefined : touching(editor, layer, mode);
    const pairNode = pair ? node.parentElement?.querySelector<HTMLElement>(`[data-layer="${CSS.escape(pair.id)}"]`) : null;
    const near = marks(editor, pair ? [layer, pair] : [layer], scale.now(), scale.pps);
    const copy = mode === "move" && event.altKey;
    const start = event.clientX;
    let moved = false;
    node.setPointerCapture(event.pointerId);
    const move = (next: PointerEvent): void => {
      const dt = (next.clientX - start) / scale.pps;
      if (!moved && Math.abs(next.clientX - start) < 3) return;
      if (!moved && copy) leaveCopy(node, layer, editor);
      moved = true;
      if (mode === "move") {
        slide(layer, stick(near, next, from + dt, to - from), to - from, editor);
        moveRow(node, layer, next);
      } else resize(layer, pair, mode, stick(near, next, mode === "in" ? from + dt : to + dt, null), editor);
      place(node, layer, editor, scale);
      if (pair && pairNode) place(pairNode, pair, editor, scale);
      editor.changed("move");
    };
    const end = (): void => {
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", end);
      node.removeEventListener("pointercancel", end);
      if (moved) editor.changed("layers");
    };
    node.addEventListener("pointermove", move);
    node.addEventListener("pointerup", end);
    node.addEventListener("pointercancel", end);
  });
}

/** A vertical drag takes the clip to the row under the pointer. */
function moveRow(node: HTMLElement, layer: Layer, event: PointerEvent): void {
  const lane = document.elementsFromPoint(event.clientX, event.clientY).find((el) => el instanceof HTMLElement && el.dataset.row !== undefined);
  if (!(lane instanceof HTMLElement) || lane.dataset.row === undefined || lane.dataset.row === layer.row) return;
  layer.row = lane.dataset.row;
  lane.append(node);
}

function clip(layer: Layer, editor: Editor, scale: Scale): HTMLElement {
  const effect = editor.effect(layer.effect);
  const empty = layer.effect === "";
  const node = element("div", "tl-clip", empty ? t("stage.effect.empty") : (effect?.name ?? layer.effect));
  node.dataset.layer = layer.id;
  node.style.setProperty("--clip", `hsl(${hue(layer.effect)} 70% 42%)`);
  if (empty) node.classList.add("empty");
  else if (!effect) {
    node.classList.add("missing");
    node.title = t("stage.effect.missing");
  }
  // The grips show the resize cursor. The drag reads the place of the press, not the grip.
  node.append(element("span", "tl-grip in"), element("span", "tl-grip out"));
  node.classList.toggle("selected", editor.selected === layer.id);
  place(node, layer, editor, scale);
  drag(node, layer, editor, scale);
  return node;
}

/** A new layer of 4 s at `at` on `row`, with no effect. The inspector shows it, to pick the effect. */
function add(editor: Editor, row: string, at: number): void {
  const from = round(Math.max(0, Math.min(editor.duration - MIN_S, at)));
  const layer: Layer = { id: editor.newId(), row, effect: "", from, to: round(Math.min(editor.duration, from + NEW_S)) };
  editor.data.rows ??= editor.rows();
  editor.data.layers.push(layer);
  editor.selected = layer.id;
  editor.changed("layers");
}

/** Delete the selected clip, or the selected cue. */
export function remove(editor: Editor): void {
  if (editor.cues) {
    removeCue(editor);
    return;
  }
  const id = editor.selected;
  if (id === null) return;
  const index = editor.data.layers.findIndex((layer) => layer.id === id);
  if (index < 0) return;
  editor.data.layers.splice(index, 1);
  editor.selected = null;
  editor.changed("layers");
}

export function addRow(editor: Editor): void {
  const list = editor.rows();
  let n = list.length + 1;
  while (list.some((row) => row.id === `row-${n}`)) n += 1;
  editor.data.rows = [...list, { id: `row-${n}`, label: t("stage.row", { n: String(n) }) }];
  editor.changed("rows");
}

/** One `[label, lane]` pair per row. */
export function rows(editor: Editor, scale: Scale): [HTMLElement, HTMLElement][] {
  if (editor.cues) return cueRows(editor, scale);
  return editor.rows().map((row) => {
    const label = rowLabel(editor, row);
    const lane = element("div", "tl-lane tl-clips");
    lane.dataset.row = row.id;
    const mine = editor.data.layers.filter((layer) => layer.row === row.id);
    const { level, levels } = stack(mine, editor.duration);
    lane.style.minHeight = `${2 * PAD_PX + (levels - 1) * LEVEL_PX + CLIP_PX}px`;
    for (const layer of mine) {
      const node = clip(layer, editor, scale);
      node.style.top = `${PAD_PX + (level.get(layer.id) ?? 0) * LEVEL_PX}px`;
      lane.append(node);
    }
    lane.addEventListener("click", (event) => {
      if (event.target !== lane) return;
      add(editor, row.id, (event.clientX - lane.getBoundingClientRect().left) / scale.pps);
    });
    return [label, lane];
  });
}

/** Mark the selected clip, with no new drawing. */
export function mark(root: HTMLElement, editor: Editor): void {
  markCue(root, editor);
  for (const node of root.querySelectorAll<HTMLElement>(".tl-clip")) node.classList.toggle("selected", node.dataset.layer === editor.selected);
}
