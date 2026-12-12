// The parts of the tools of the grid: the size and the sides of the screen.

import { errorLine, model } from "./model.ts";
import type { Side } from "./grid-fill.ts";
import { LIMITS } from "../../core/dreamview.ts";
import { ARROW } from "../../components/icon/icon.ts";
import { iconButton } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";

/** The tool of a drag on the grid. */
export type Tool = "place" | "erase";

function numberField(label: string, value: number, change: (value: number) => void): HTMLInputElement {
  const input = element("input", "dreamview-number");
  input.type = "number";
  input.min = "1";
  input.step = "1";
  input.value = String(value);
  input.setAttribute("aria-label", label);
  input.addEventListener("change", () => {
    change(Math.round(Number(input.value)));
  });
  return input;
}

/** The columns and the rows of the grid. `resized` runs after a change. */
export function sizeFields(resized: () => void): HTMLElement {
  const grid = model().screen.grid;
  const box = element("span", "dreamview-size");
  const resize = (cols: number, rows: number): void => {
    grid.cols = Math.max(LIMITS.cols[0], Math.min(LIMITS.cols[1], cols));
    grid.rows = Math.max(LIMITS.rows[0], Math.min(LIMITS.rows[1], rows));
    resized();
  };
  const cols = numberField(t("dreamview.grid.cols"), grid.cols, (value) => {
    resize(value, grid.rows);
    cols.value = String(grid.cols);
  });
  const rows = numberField(t("dreamview.grid.rows"), grid.rows, (value) => {
    resize(grid.cols, value);
    rows.value = String(grid.rows);
  });
  cols.max = String(LIMITS.cols[1]);
  rows.max = String(LIMITS.rows[1]);
  box.append(cols, "×", rows, errorLine("cols"), errorLine("rows"));
  return box;
}

export function sides(apply: (edge: Side) => void): HTMLElement {
  const box = element("span", "dreamview-sides");
  for (const edge of ["top", "left", "right", "bottom"] as const) {
    const node = iconButton(ARROW, t(`dreamview.grid.side.${edge}`), { round: true });
    node.classList.add(`dreamview-side-${edge}`);
    node.addEventListener("click", () => {
      apply(edge);
    });
    box.append(node);
  }
  return box;
}

