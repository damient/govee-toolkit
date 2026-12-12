// The changes of the cells of the grid: paint, box fill, erase. No DOM.

import type { Cell } from "../../core/dreamview.ts";

/** The light and the zone range that the user paints with. `from` can be above `to`: the range runs backward. */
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

export const boxOf = (col0: number, row0: number, col1: number, row1: number): Box => ({
  col0: Math.min(col0, col1),
  row0: Math.min(row0, row1),
  col1: Math.max(col0, col1),
  row1: Math.max(row0, row1),
});

const inside = (cell: Cell, box: Box): boolean =>
  cell.col >= box.col0 && cell.col <= box.col1 && cell.row >= box.row0 && cell.row <= box.row1;

/** `cells` with each cell of `added` in place of the cell at its position. */
function put(cells: Cell[], added: Cell[]): Cell[] {
  const taken = new Set(added.map((cell) => `${String(cell.col)},${String(cell.row)}`));
  return [...cells.filter((cell) => !taken.has(`${String(cell.col)},${String(cell.row)}`)), ...added];
}

/** Every cell of `box` takes the whole range of `brush`. */
export function paint(cells: Cell[], brush: Brush, box: Box): Cell[] {
  const added: Cell[] = [];
  const [from, to] = [Math.min(brush.from, brush.to), Math.max(brush.from, brush.to)];
  for (let row = box.row0; row <= box.row1; row += 1) {
    for (let col = box.col0; col <= box.col1; col += 1) added.push({ col, row, device: brush.device, from, to });
  }
  return put(cells, added);
}

/**
 * Spread the range of `brush` over `box`, along its longer side: from the left, or from the top. The cells of one
 * column, or of one row, share their zones. With fewer zones than cells, the cells next to each other share a zone.
 */
export function spread(cells: Cell[], brush: Brush, box: Box): Cell[] {
  const wide = box.col1 - box.col0 >= box.row1 - box.row0;
  const steps = wide ? box.col1 - box.col0 + 1 : box.row1 - box.row0 + 1;
  const zones = Math.abs(brush.to - brush.from) + 1;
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

export function erase(cells: Cell[], box: Box): Cell[] {
  return cells.filter((cell) => !inside(cell, box));
}

/** The cells that a grid of `cols` × `rows` keeps. */
export function trim(cells: Cell[], cols: number, rows: number): Cell[] {
  return cells.filter((cell) => cell.col < cols && cell.row < rows);
}
