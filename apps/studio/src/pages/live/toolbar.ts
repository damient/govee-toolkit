// The title row of Live. Live mode: the name of the grid, then the tabs of the grids, Edit and Add.
// Edit mode: a field for the name, then Size, Delete, Cancel and Save.

import { EDIT, PLUS, TRASH, icon } from "../../components/icon/icon.ts";
import { type Grid, NAME_MAX } from "../../core/live.ts";
import { button } from "../../components/button/button.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";

const SIZE = "M4 4h16v16H4zM4 12h16M12 4v16";

export interface Toolbar {
  grids: Grid[];
  /** The grid on the screen: in Edit mode, the draft. */
  current: Grid | null;
  editing: boolean;
  select: (id: string) => void;
  edit: () => void;
  create: () => void;
  rename: (name: string) => void;
  resize: () => void;
  remove: () => void;
  cancel: () => void;
  save: () => void;
}

let count = 0;

function tabs(bar: Toolbar): HTMLElement {
  const group = element("div", "seg live-tabs");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", t("live.grids"));
  const name = `live-${String((count += 1))}`;
  for (const grid of bar.grids) {
    const wrap = element("label", "");
    const input = element("input", "");
    input.type = "radio";
    input.name = name;
    input.value = grid.id;
    input.checked = grid.id === bar.current?.id;
    input.addEventListener("change", () => {
      bar.select(grid.id);
    });
    wrap.append(input, grid.name);
    group.append(wrap);
  }
  return group;
}

function iconButton(path: string, label: string, run: () => void): HTMLButtonElement {
  const node = element("button", "icon-button live-tool");
  node.type = "button";
  node.setAttribute("aria-label", label);
  node.title = label;
  node.append(icon(path));
  node.addEventListener("click", run);
  return node;
}

function editEnd(bar: Toolbar): Node[] {
  const size = iconButton(SIZE, t("live.grid.size"), bar.resize);
  const remove = iconButton(TRASH, t("live.grid.delete"), bar.remove);
  remove.classList.add("danger");
  const cancel = button(t("modal.cancel"));
  cancel.addEventListener("click", bar.cancel);
  const save = button(t("live.grid.save"), { primary: true });
  save.addEventListener("click", bar.save);
  return [size, remove, cancel, save];
}

/** The name of the grid in Edit mode. Each key changes the draft. */
function nameField(grid: Grid, rename: (name: string) => void): HTMLInputElement {
  const input = element("input", "page-title live-title-input");
  input.value = grid.name;
  input.maxLength = NAME_MAX;
  input.setAttribute("aria-label", t("live.grid.name"));
  input.addEventListener("input", () => {
    rename(input.value);
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") input.blur();
  });
  return input;
}

/** The title row. With no grid, the title of the page alone. */
export function head(bar: Toolbar): HTMLElement {
  const grid = bar.current;
  if (grid === null) return title({ text: t("nav.live") });
  if (!bar.editing) {
    const end = [tabs(bar), iconButton(EDIT, t("live.grid.edit"), bar.edit), iconButton(PLUS, t("live.grid.new"), bar.create)];
    const row = title({ text: grid.name, end });
    row.classList.add("live-head");
    return row;
  }
  const row = title({ text: "", end: editEnd(bar) });
  row.classList.add("live-head", "editing");
  row.querySelector(".page-title")?.replaceWith(nameField(grid, bar.rename));
  return row;
}
