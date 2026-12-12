// The changes of the cells of the grid: place, erase, a side of the screen, reverse, and the history. No DOM.

import type { Cell } from "../../core/dreamview.ts";

/** The light and the zone range that the user places. `from` can be above `to`: the range runs backward. */
export interface Brush {
  device: string;
  from: number;
  to: number;
}

/** A rectangle of cells, both corners included. */
export interface Box {
  col0: number;
  row0: number;
  col1: number;
  row1: number;
}

export type Side = "top" | "right" | "bottom" | "left";

export const boxOf = (col0: number, row0: number, col1: number, row1: number): Box => ({
  col0: Math.min(col0, col1),
  row0: Math.min(row0, row1),
  col1: Math.max(col0, col1),
  row1: Math.max(row0, row1),
});

const inside = (cell: Cell, box: Box): boolean =>
  cell.col >= box.col0 && cell.col <= box.col1 && cell.row >= box.row0 && cell.row <= box.row1;

const low = (brush: Brush): number => Math.min(brush.from, brush.to);
const high = (brush: Brush): number => Math.max(brush.from, brush.to);

/** True when the zones of `cell` are all in the range of `brush`, on its light. */
const within = (cell: Cell, brush: Brush): boolean =>
  cell.device === brush.device && cell.from >= low(brush) && cell.to <= high(brush);

/** `cells` with each cell of `added` in place of the cell at its position. */
function put(cells: Cell[], added: Cell[]): Cell[] {
  const taken = new Set(added.map((cell) => `${String(cell.col)},${String(cell.row)}`));
  return [...cells.filter((cell) => !taken.has(`${String(cell.col)},${String(cell.row)}`)), ...added];
}

/**
 * Spread the range of `brush` over `box`, along its longer side: from the left, or from the top. The cells of one
 * column, or of one row, share their zones. With fewer zones than cells, the cells next to each other share a zone.
 */
export function spread(cells: Cell[], brush: Brush, box: Box): Cell[] {
  const wide = box.col1 - box.col0 >= box.row1 - box.row0;
  const steps = wide ? box.col1 - box.col0 + 1 : box.row1 - box.row0 + 1;
  const zones = high(brush) - low(brush) + 1;
  const sign = brush.to >= brush.from ? 1 : -1;
  const added: Cell[] = [];
  for (let row = box.row0; row <= box.row1; row += 1) {
    for (let col = box.col0; col <= box.col1; col += 1) {
      const step = wide ? col - box.col0 : row - box.row0;
      const first = Math.floor((step * zones) / steps);
      const last = Math.max(first, Math.floor(((step + 1) * zones) / steps) - 1);
      const [a, b] = [brush.from + sign * first, brush.from + sign * last];
      added.push({ col, row, device: brush.device, from: Math.min(a, b), to: Math.max(a, b) });
    }
  }
  return put(cells, added);
}

/** Spread `brush` over `box`. The zones of `brush` leave the cells where they were: a second place moves them. */
export function place(cells: Cell[], brush: Brush, box: Box): Cell[] {
  return spread(
    cells.filter((cell) => !within(cell, brush)),
    brush,
    box,
  );
}

/** Place `brush` along one side of the screen, clockwise: top from the left, right from the top, and so on. */
export function side(cells: Cell[], brush: Brush, edge: Side, cols: number, rows: number): Cell[] {
  const backward = { ...brush, from: brush.to, to: brush.from };
  if (edge === "top") return place(cells, brush, boxOf(0, 0, cols - 1, 0));
  if (edge === "right") return place(cells, brush, boxOf(cols - 1, 0, cols - 1, rows - 1));
  if (edge === "bottom") return place(cells, backward, boxOf(0, rows - 1, cols - 1, rows - 1));
  return place(cells, backward, boxOf(0, 0, 0, rows - 1));
}

/** Run the zones of `brush` backward in the cells that hold them. */
export function reverse(cells: Cell[], brush: Brush): Cell[] {
  const sum = low(brush) + high(brush);
  return cells.map((cell) => (within(cell, brush) ? { ...cell, from: sum - cell.to, to: sum - cell.from } : cell));
}

/** Erase the cells of `box`: the cells of `device` alone, or of every light when `device` is empty. */
export function erase(cells: Cell[], box: Box, device: string): Cell[] {
  return cells.filter((cell) => !inside(cell, box) || (device !== "" && cell.device !== device));
}

/** The cells that a grid of `cols` × `rows` keeps. */
export function trim(cells: Cell[], cols: number, rows: number): Cell[] {
  return cells.filter((cell) => cell.col < cols && cell.row < rows);
}

/** The zones of `device` that a cell holds. */
export function placed(cells: Cell[], device: string): Set<number> {
  const zones = new Set<number>();
  for (const cell of cells) {
    if (cell.device !== device) continue;
    for (let zone = cell.from; zone <= cell.to; zone += 1) zones.add(zone);
  }
  return zones;
}

/** The steps that the user can take back. */
const DEPTH = 100;

export interface History {
  /** Keep `cells` as the state before a change. */
  push: (cells: Cell[]) => void;
  /** The state before the last change, or null. `now` goes on the stack of redo. */
  undo: (now: Cell[]) => Cell[] | null;
  redo: (now: Cell[]) => Cell[] | null;
  can: () => { undo: boolean; redo: boolean };
}

/** Take the last state of `from`, and keep `now` on `to`. */
function shift(from: Cell[][], to: Cell[][], now: Cell[]): Cell[] | null {
  const next = from.pop();
  if (next === undefined) return null;
  to.push(now);
  return next;
}

export function history(): History {
  const back: Cell[][] = [];
  let ahead: Cell[][] = [];
  return {
    push: (cells) => {
      back.push(cells);
      if (back.length > DEPTH) back.shift();
      ahead = [];
    },
    undo: (now) => shift(back, ahead, now),
    redo: (now) => shift(ahead, back, now),
    can: () => ({ undo: back.length > 0, redo: ahead.length > 0 }),
  };
}
