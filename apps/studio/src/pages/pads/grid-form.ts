import { type Grid, SIDE } from "../../core/pads.ts";
import { TRASH } from "../../components/icon/icon.ts";
import { field } from "../../components/scene-form/scene-form.ts";
import { ask } from "../../components/modal/modal.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";

export interface GridSize {
  columns: number;
  rows: number;
}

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

export async function askSize(start: GridSize): Promise<GridSize | null> {
  const columns = sizeSelect(start.columns);
  const rows = sizeSelect(start.rows);
  const content = element("div", "pads-form-size");
  content.append(field(t("pads.grid.columns"), columns), field(t("pads.grid.rows"), rows));
  const sure = await ask({
    title: t("pads.grid.size"),
    content,
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("pads.grid.apply"), value: true, primary: true },
    ],
  });
  return sure ? { columns: Number(columns.value), rows: Number(rows.value) } : null;
}

export const lostPads = (grid: Grid, columns: number, rows: number): number =>
  grid.pads.filter((pad) => Math.floor(pad.at / grid.columns) >= rows || pad.at % grid.columns >= columns).length;

export function confirmDelete(grid: Grid): Promise<boolean> {
  return ask({
    icon: TRASH,
    title: t("library.delete.title", { name: grid.name }),
    body: t("pads.grid.delete.body"),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("library.delete"), value: true, primary: true },
    ],
  });
}

export function confirmShrink(count: number): Promise<boolean> {
  return ask({
    title: t("pads.grid.lost.title"),
    body: t("pads.grid.lost.body", { count: String(count) }),
    actions: [
      { label: t("modal.cancel"), value: false },
      { label: t("pads.grid.lost.confirm"), value: true, primary: true },
    ],
  });
}
