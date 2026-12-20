import { iconButton } from "../../components/button/button.ts";
import { EDIT, TRASH } from "../../components/icon/icon.ts";
import { type Grid, NAME_MAX } from "../../core/pads.ts";
import type { SaveButton } from "../../components/save/save.ts";
import { t } from "../../core/i18n.ts";
import { title } from "../../components/title/title.ts";
import type { Room } from "../../core/api.ts";
import { roomSelect } from "../library/room-select.ts";

const SIZE = "M4 4h16v16H4zM4 12h16M12 4v16";

export interface Toolbar {
  /** In Edit mode, the draft. */
  current: Grid;
  editing: boolean;
  /** It has no Delete. */
  fresh: boolean;
  edit: () => void;
  rename: (name: string) => void;
  rooms: readonly Room[];
  /** `null`: the grid belongs to no room. */
  setRoom: (room: string | null) => void;
  resize: () => void;
  remove: () => void;
  /** One button for the life of the page: it holds the keys and the question before a leave. */
  save: SaveButton;
}

function roundButton(path: string, label: string, run: () => void): HTMLButtonElement {
  const node = iconButton(path, label, { round: true });
  node.addEventListener("click", run);
  return node;
}

/** The name field and the room change the draft without a redraw: each one checks Save again. */
function editEnd(bar: Toolbar): Node[] {
  const { button: save, update } = bar.save;
  const room = roomSelect(bar.rooms, bar.current.room ?? null, (next) => {
    bar.setRoom(next);
    update();
  });
  room.hidden = bar.rooms.length === 0;
  const size = roundButton(SIZE, t("pads.grid.size"), bar.resize);
  const remove = roundButton(TRASH, t("pads.grid.delete"), bar.remove);
  remove.classList.add("danger");
  return bar.fresh ? [room, size, save] : [room, size, remove, save];
}

export function head(bar: Toolbar): HTMLElement {
  const grid = bar.current;
  if (!bar.editing) {
    const row = title({ text: grid.name, back: "/stage", end: [roundButton(EDIT, t("pads.grid.edit"), bar.edit)] });
    row.classList.add("pads-head");
    return row;
  }
  bar.save.update();
  const rename = (name: string): void => {
    bar.rename(name);
    bar.save.update();
  };
  const edit = { label: t("pads.grid.name"), maxLength: NAME_MAX, input: rename };
  const row = title({ text: grid.name, back: "/stage", end: editEnd(bar), edit });
  row.classList.add("pads-head", "editing");
  return row;
}
