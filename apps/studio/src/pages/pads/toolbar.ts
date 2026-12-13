import { iconButton } from "../../components/button/button.ts";
import { EDIT, TRASH } from "../../components/icon/icon.ts";
import { type Grid, NAME_MAX } from "../../core/pads.ts";
import { button } from "../../components/button/button.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";

const SIZE = "M4 4h16v16H4zM4 12h16M12 4v16";

export interface Toolbar {
  /** In Edit mode, the draft. */
  current: Grid;
  editing: boolean;
  /** It has no Delete. */
  fresh: boolean;
  edit: () => void;
  rename: (name: string) => void;
  resize: () => void;
  remove: () => void;
  save: () => void;
}

function roundButton(path: string, label: string, run: () => void): HTMLButtonElement {
  const node = iconButton(path, label, { round: true });
  node.addEventListener("click", run);
  return node;
}

function editEnd(bar: Toolbar): Node[] {
  const size = roundButton(SIZE, t("pads.grid.size"), bar.resize);
  const remove = roundButton(TRASH, t("pads.grid.delete"), bar.remove);
  remove.classList.add("danger");
  const save = button(t("pads.grid.save"), { primary: true });
  save.addEventListener("click", bar.save);
  return bar.fresh ? [size, save] : [size, remove, save];
}

export function head(bar: Toolbar): HTMLElement {
  const grid = bar.current;
  if (!bar.editing) {
    const row = title({ text: grid.name, back: "/stage", end: [roundButton(EDIT, t("pads.grid.edit"), bar.edit)] });
    row.classList.add("pads-head");
    return row;
  }
  const edit = { label: t("pads.grid.name"), maxLength: NAME_MAX, input: bar.rename };
  const row = title({ text: grid.name, back: "/stage", end: editEnd(bar), edit });
  row.classList.add("pads-head", "editing");
  return row;
}
