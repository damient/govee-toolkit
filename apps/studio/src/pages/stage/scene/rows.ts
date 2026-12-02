// The name cell of a row: a double click renames the row, a drag moves it up
// or down.

import type { Editor } from "./edit.ts";
import type { Row } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import { nameInput } from "../../setup/room.ts";
import { t } from "../../../core/i18n.ts";

/** A press must move this far before it drags the row. */
const DRAG_PX = 4;

function rename(editor: Editor, id: string, label: string): void {
  const rows = editor.rows();
  const row = rows.find((r) => r.id === id);
  if (!row || row.label === label) return;
  row.label = label;
  editor.data.rows = rows;
  editor.changed("rows");
}

function edit(cell: HTMLElement, editor: Editor, row: Row): void {
  const input = nameInput(row.label, (name) => {
    if (name === null || name === "" || name === row.label) cell.replaceChildren(row.label);
    else rename(editor, row.id, name);
  });
  input.placeholder = "";
  input.setAttribute("aria-label", t("stage.row.name"));
  cell.replaceChildren(input);
  input.focus();
  input.select();
}

/** The index before which a drop at `y` puts the row, and the row that shows the line. */
function dropAt(cells: HTMLElement[], y: number): { index: number; mark: HTMLElement | undefined; after: boolean } {
  const index = cells.findIndex((c) => {
    const box = c.getBoundingClientRect();
    return y < box.top + box.height / 2;
  });
  if (index < 0) return { index: cells.length, mark: cells.at(-1), after: true };
  return { index, mark: cells[index], after: false };
}

function move(editor: Editor, id: string, index: number): void {
  const rows = editor.rows();
  const from = rows.findIndex((r) => r.id === id);
  const to = from < index ? index - 1 : index;
  if (from < 0 || to === from) return;
  const [row] = rows.splice(from, 1);
  if (!row) return;
  rows.splice(to, 0, row);
  editor.data.rows = rows;
  editor.changed("rows");
}

function drag(cell: HTMLElement, editor: Editor, row: Row): void {
  cell.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || cell.querySelector("input")) return;
    const lanes = cell.closest(".tl-content");
    if (!lanes) return;
    const cells = [...lanes.querySelectorAll<HTMLElement>(".tl-label[data-row]")];
    const start = event.clientY;
    let moved = false;
    let drop: ReturnType<typeof dropAt> | null = null;
    const clear = (): void => {
      for (const c of cells) c.parentElement?.classList.remove("tl-drop-before", "tl-drop-after");
    };
    cell.setPointerCapture(event.pointerId);
    const onMove = (next: PointerEvent): void => {
      if (!moved && Math.abs(next.clientY - start) < DRAG_PX) return;
      moved = true;
      document.body.classList.add("tl-row-dragging");
      clear();
      drop = dropAt(cells, next.clientY);
      drop.mark?.parentElement?.classList.add(drop.after ? "tl-drop-after" : "tl-drop-before");
    };
    const end = (): void => {
      cell.removeEventListener("pointermove", onMove);
      cell.removeEventListener("pointerup", end);
      cell.removeEventListener("pointercancel", end);
      document.body.classList.remove("tl-row-dragging");
      clear();
      if (moved && drop) move(editor, row.id, drop.index);
    };
    cell.addEventListener("pointermove", onMove);
    cell.addEventListener("pointerup", end);
    cell.addEventListener("pointercancel", end);
  });
}

export function rowLabel(editor: Editor, row: Row): HTMLElement {
  const cell = element("div", "tl-label tl-row-name", row.label);
  cell.dataset.row = row.id;
  cell.addEventListener("dblclick", () => {
    edit(cell, editor, row);
  });
  drag(cell, editor, row);
  return cell;
}
