// What a drag carries in Edit mode: a cell of the grid, or an item of the panel.

import type { Pad } from "../../core/live.ts";

const CELL = "application/x-live-cell";
const ITEM = "application/x-live-item";

export type Target = Omit<Pad, "at">;

export type Carried = { cell: number } | { item: Target };

export function carryCell(event: DragEvent, at: number): void {
  event.dataTransfer?.setData(CELL, String(at));
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

export function carryItem(event: DragEvent, target: Target): void {
  event.dataTransfer?.setData(ITEM, JSON.stringify(target));
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "copy";
}

/** The drag carries a cell, or an item when `items` is true. The data is unreadable before the drop. */
export function carries(event: DragEvent, items: boolean): boolean {
  const types = event.dataTransfer?.types ?? [];
  return types.includes(CELL) || (items && types.includes(ITEM));
}

function isTarget(value: unknown): value is Target {
  if (typeof value !== "object" || value === null || !("kind" in value)) return false;
  return ["basic", "stage", "track"].includes(String(value.kind));
}

/** What the drop of `event` carries, or `null` for anything else. */
export function dropped(event: DragEvent): Carried | null {
  const data = event.dataTransfer;
  if (!data) return null;
  const cell = data.getData(CELL);
  if (cell !== "" && Number.isInteger(Number(cell))) return { cell: Number(cell) };
  const item = data.getData(ITEM);
  if (item === "") return null;
  try {
    const value: unknown = JSON.parse(item);
    return isTarget(value) ? { item: value } : null;
  } catch {
    return null;
  }
}

/** Mark `node` while a drag that it takes is over it, and call `drop` with what the drag carries. */
export function dropZone(node: HTMLElement, items: boolean, drop: (carried: Carried) => void): void {
  node.addEventListener("dragover", (event) => {
    if (!carries(event, items)) return;
    event.preventDefault();
    node.classList.add("over");
  });
  node.addEventListener("dragleave", (event) => {
    if (!(event.relatedTarget instanceof Node && node.contains(event.relatedTarget))) node.classList.remove("over");
  });
  node.addEventListener("drop", (event) => {
    node.classList.remove("over");
    const carried = dropped(event);
    if (carried === null) return;
    event.preventDefault();
    drop(carried);
  });
}
