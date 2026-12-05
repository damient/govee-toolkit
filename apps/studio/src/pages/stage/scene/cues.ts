// The rows of a `cues` scene: one row per light of the room. A cue is a block
// from its `at` to the next cue of its row, with a swatch of its look. The
// head of a block takes the pointer: drag it to move the cue between its
// neighbours. A click on the rest of a row adds a cue.

import { cueText, nameLight, swatch } from "./cue-look.ts";
import { magnet, marks } from "./snap.ts";
import type { Cue } from "../../../core/stage.ts";
import type { Editor } from "./edit.ts";
import type { Scale } from "./clips.ts";
import { addCue, bounds } from "./cue-ops.ts";
import { element } from "../../../core/dom.ts";
import { round } from "./fit.ts";

/** A press must move this far before it drags the cue. */
const DRAG_PX = 3;

/** The end of `cue`: the `at` of the next cue of its row, else the end of the scene. */
function endOf(cue: Cue, editor: Editor): number {
  let end = editor.duration;
  for (const other of editor.cueList()) {
    if (other === cue || other.row !== cue.row) continue;
    if (other.at > cue.at || (other.at === cue.at && editor.cueList().indexOf(other) > editor.cueList().indexOf(cue))) end = Math.min(end, other.at);
  }
  return end;
}

function place(node: HTMLElement, cue: Cue, editor: Editor, scale: Scale): void {
  const width = Math.max(2, (endOf(cue, editor) - cue.at) * scale.pps);
  node.style.left = `${cue.at * scale.pps}px`;
  node.style.width = `${width}px`;
}

/** Place every block again: a move changes the end of the block before it. */
function placeAll(root: Element, editor: Editor, scale: Scale): void {
  for (const node of root.querySelectorAll<HTMLElement>(".tl-cue")) {
    const cue = editor.cue(node.dataset.cue ?? null);
    if (cue) place(node, cue, editor, scale);
  }
}

function drag(head: HTMLElement, node: HTMLElement, cue: Cue, editor: Editor, scale: Scale): void {
  head.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.stopPropagation();
    editor.select(cue.id);
    const near = marks(editor, [cue], scale.now(), scale.pps);
    const start = event.clientX;
    const from = cue.at;
    const [low, high] = bounds(editor, cue);
    let moved = false;
    head.setPointerCapture(event.pointerId);
    const move = (next: PointerEvent): void => {
      if (!moved && Math.abs(next.clientX - start) < DRAG_PX) return;
      moved = true;
      const at = from + (next.clientX - start) / scale.pps;
      const stuck = !magnet.on || next.metaKey || next.ctrlKey ? at : (near(at) ?? at);
      cue.at = round(Math.max(low, Math.min(high, stuck)));
      const root = node.closest(".tl-content");
      if (root) placeAll(root, editor, scale);
      editor.changed("move");
    };
    const end = (): void => {
      head.removeEventListener("pointermove", move);
      head.removeEventListener("pointerup", end);
      head.removeEventListener("pointercancel", end);
      if (moved) editor.changed("cues");
    };
    head.addEventListener("pointermove", move);
    head.addEventListener("pointerup", end);
    head.addEventListener("pointercancel", end);
  });
}

function block(cue: Cue, editor: Editor, scale: Scale): HTMLElement {
  const light = nameLight(cue, editor.lights?.ids() ?? []);
  const node = element("div", "tl-cue");
  node.dataset.cue = cue.id;
  const look = swatch(cue.set, light);
  if (look !== null) node.style.setProperty("--cue", look);
  const head = element("div", "tl-cue-head");
  const text = cueText(cue, light);
  head.title = text;
  head.append(element("span", "tl-cue-swatch"), element("span", "tl-cue-text", text));
  node.append(element("span", "tl-cue-hold"), head);
  node.classList.toggle("selected", editor.selected === cue.id);
  place(node, cue, editor, scale);
  drag(head, node, cue, editor, scale);
  return node;
}

/** One `[label, lane]` pair per row. */
export function cueRows(editor: Editor, scale: Scale): [HTMLElement, HTMLElement][] {
  return editor.rows().map((row) => {
    const lane = element("div", "tl-lane tl-clips tl-cues");
    lane.dataset.row = row.id;
    for (const cue of editor.cueList()) if (cue.row === row.id) lane.append(block(cue, editor, scale));
    lane.addEventListener("click", (event) => {
      if (event.target !== lane) return;
      addCue(editor, row.id, (event.clientX - lane.getBoundingClientRect().left) / scale.pps);
    });
    return [element("div", "tl-label", row.label), lane];
  });
}

/** Mark the selected cue, with no new drawing. */
export function markCue(root: HTMLElement, editor: Editor): void {
  for (const node of root.querySelectorAll<HTMLElement>(".tl-cue")) node.classList.toggle("selected", node.dataset.cue === editor.selected);
}
