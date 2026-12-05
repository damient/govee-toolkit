// The modals of a grid: its size, and the questions before a delete or a resize.

import { type Grid, SIDE } from "../../core/live.ts";
import { TRASH } from "../../components/icon/icon.ts";
import { field } from "../home/scene-form.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";

export interface GridSize {
  columns: number;
  rows: number;
}

/** The size of a new grid. */
export const START: GridSize = { columns: 4, rows: 3 };

function sizeSelect(value: number): HTMLSelectElement {
  const select = element("select", "");
  for (let n = 1; n <= SIDE; n += 1) {
    const option = element("option", "", String(n));
    option.value = String(n);
    select.append(option);
  }
  select.value = String(value);
  return select;
}

/** Ask the number of columns and of rows. `null` when the user cancels. */
export async function askSize(start: GridSize): Promise<GridSize | null> {
  const columns = sizeSelect(start.columns);
  const rows = sizeSelect(start.rows);
  const content = element("div", "live-form-size");
  content.append(field(t("live.grid.columns"), columns), field(t("live.grid.rows"), rows));
  const sure = await ask({
    title: t("live.grid.size"),
    content,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("live.grid.apply"), value: true, primary: true },
    ],
  });
  return sure ? { columns: Number(columns.value), rows: Number(rows.value) } : null;
}

/** The number of pads of `grid` outside `columns` × `rows`. */
export const lostPads = (grid: Grid, columns: number, rows: number): number =>
  grid.pads.filter((pad) => Math.floor(pad.at / grid.columns) >= rows || pad.at % grid.columns >= columns).length;

/** Ask before a delete of `grid`. */
export function confirmDelete(grid: Grid): Promise<boolean> {
  return ask({
    icon: TRASH,
    title: t("library.delete.title", { name: grid.name }),
    body: t("live.grid.delete.body"),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("library.delete"), value: true, primary: true },
    ],
  });
}

/** Ask before a resize that removes `count` pads. */
export function confirmShrink(count: number): Promise<boolean> {
  return ask({
    title: t("live.grid.lost.title"),
    body: t("live.grid.lost.body", { count: String(count) }),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("live.grid.lost.confirm"), value: true, primary: true },
    ],
  });
}
