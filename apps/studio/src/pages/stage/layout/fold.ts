// A choice of tiles that shows the chosen tile alone, with a button that opens the tiles. A click on a tile closes them.

import { changed } from "./model.ts";
import { element } from "../../../core/dom.ts";
import { line } from "../../../components/line/line.ts";
import { EDIT, icon } from "../../../components/icon/icon.ts";
import { iconButton } from "../../../components/button/button.ts";

/** The key of the choice whose tiles are open. A key holds the block id, so another block shows its choices closed. */
let open: string | null = null;

export interface Chosen {
  icon: string;
  label: string;
}

/** `edit` names the button that opens `tiles`. Opening and closing save nothing and make no undo step. */
export function folded(key: string, title: string, chosen: Chosen, edit: string, tiles: () => HTMLElement): HTMLElement {
  if (open !== key) {
    const chip = element("span", "stage-kind");
    chip.append(icon(chosen.icon), element("span", "stage-tile-name", chosen.label));
    const button = iconButton(EDIT, edit);
    button.addEventListener("click", () => {
      open = key;
      changed({ save: false });
    });
    return line(title, chip, button);
  }
  const box = tiles();
  box.addEventListener("click", (event) => {
    if (!(event.target instanceof HTMLInputElement)) return;
    open = null;
    changed({ save: false });
  });
  return box;
}
