// The rows of the timeline: one clip per layer. Drag a clip to move it, drag
// an edge to resize it, double-click a row to add one.

import { type Editor, span } from "./edit.ts";
import type { Layer } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import { hue } from "../layout/model.ts";
import { t } from "../../../core/i18n.ts";
import { toast } from "../../../components/toast/toast.ts";

const EDGE_PX = 6;
const MIN_S = 0.1;
const NEW_S = 4;

const round = (v: number): number => Math.round(v * 100) / 100;

/** The geometry that the timeline gives the rows. */
export interface Scale {
  /** Pixels per second. */
  pps: number;
}

function place(node: HTMLElement, layer: Layer, editor: Editor, scale: Scale): void {
  const [from, to] = span(layer, editor.duration);
  node.style.left = `${from * scale.pps}px`;
  node.style.width = `${Math.max(2, (to - from) * scale.pps)}px`;
}

type Mode = "move" | "in" | "out";

function drag(node: HTMLElement, layer: Layer, editor: Editor, scale: Scale): void {
  node.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    editor.select(layer.id);
    const box = node.getBoundingClientRect();
    const x = event.clientX - box.left;
    const mode: Mode = x < EDGE_PX ? "in" : x > box.width - EDGE_PX ? "out" : "move";
    const [from, to] = span(layer, editor.duration);
    const start = event.clientX;
    let moved = false;
    node.setPointerCapture(event.pointerId);
    const move = (next: PointerEvent): void => {
      const dt = (next.clientX - start) / scale.pps;
      if (!moved && Math.abs(next.clientX - start) < 3) return;
      moved = true;
      if (mode === "in") layer.from = round(Math.max(0, Math.min(to - MIN_S, from + dt)));
      else if (mode === "out") layer.to = round(Math.min(editor.duration, Math.max(from + MIN_S, to + dt)));
      else {
        const shift = Math.max(-from, Math.min(editor.duration - to, dt));
        layer.from = round(from + shift);
        layer.to = round(to + shift);
        moveRow(node, layer, next);
      }
      place(node, layer, editor, scale);
      editor.changed("move");
    };
    const end = (): void => {
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", end);
      node.removeEventListener("pointercancel", end);
      if (moved) editor.emit("layers");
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
  const node = element("div", "tl-clip", effect?.name ?? layer.effect);
  node.dataset.layer = layer.id;
  node.style.setProperty("--clip", `hsl(${hue(layer.effect)} 70% 42%)`);
  if (!effect) {
    node.classList.add("missing");
    node.title = t("stage.effect.missing");
  }
  node.classList.toggle("selected", editor.selected === layer.id);
  place(node, layer, editor, scale);
  drag(node, layer, editor, scale);
  return node;
}

/** A new layer of 4 s at `at` on `row`, with the first effect of the library. */
function add(editor: Editor, row: string, at: number): void {
  const [first] = editor.effects();
  if (!first) {
    toast({ tone: "info", title: t("stage.effect.none") });
    return;
  }
  const from = round(Math.max(0, Math.min(editor.duration - MIN_S, at)));
  const layer: Layer = { id: editor.newId(), row, effect: first[0], from, to: round(Math.min(editor.duration, from + NEW_S)) };
  editor.data.rows ??= editor.rows();
  editor.data.layers.push(layer);
  editor.selected = layer.id;
  editor.changed("layers");
}

export function remove(editor: Editor): void {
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
  return editor.rows().map((row) => {
    const label = element("div", "tl-label", row.label);
    const lane = element("div", "tl-lane tl-clips");
    lane.dataset.row = row.id;
    for (const layer of editor.data.layers) if (layer.row === row.id) lane.append(clip(layer, editor, scale));
    lane.addEventListener("pointerdown", (event) => {
      if (event.target === lane) editor.select(null);
    });
    lane.addEventListener("dblclick", (event) => {
      if (event.target !== lane) return;
      add(editor, row.id, (event.clientX - lane.getBoundingClientRect().left) / scale.pps);
    });
    return [label, lane];
  });
}

/** Mark the selected clip, with no new drawing. */
export function mark(root: HTMLElement, editor: Editor): void {
  for (const node of root.querySelectorAll<HTMLElement>(".tl-clip")) node.classList.toggle("selected", node.dataset.layer === editor.selected);
}
