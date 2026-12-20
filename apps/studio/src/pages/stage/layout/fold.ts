// A choice of tiles that shows the chosen tile alone, with a button that opens the tiles. A click on a tile closes them.

import { changed } from "./model.ts";
import { type Tile, tiles } from "./tiles.ts";
import { element } from "../../../core/dom.ts";
import { line } from "../../../components/line/line.ts";
import { EDIT, icon } from "../../../components/icon/icon.ts";
import { iconButton } from "../../../components/button/button.ts";

/** The key of the choice whose tiles are open. A key holds the block id, so another block shows its choices closed. */
let open: string | null = null;

export interface Choice<V extends string> {
  title: string;
  items: readonly Tile<V>[];
  value: V;
  change: (value: V) => void;
  /** The name of the button that opens the tiles. */
  edit: string;
  /** Without a key, the tiles stay open. */
  key?: string;
}

/** A choice of tiles. With a key, it shows the chosen tile alone until the user opens the tiles. */
export function choice<V extends string>(c: Choice<V>): HTMLElement {
  const all = (): HTMLElement => tiles(c.title, c.items, c.value, c.change);
  const chosen = c.items.find((item) => item.value === c.value);
  if (c.key === undefined || !chosen) return all();
  return folded(c.key, c.title, chosen, c.edit, all);
}

/** Opening and closing save nothing and make no undo step. */
function folded(key: string, title: string, chosen: Tile<string>, edit: string, all: () => HTMLElement): HTMLElement {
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
  const box = all();
  box.addEventListener("click", (event) => {
    if (!(event.target instanceof HTMLInputElement)) return;
    // The click comes before the `change` of the radio: a redraw now would drop the choice. A click on the chosen tile sends no `change`.
    setTimeout(() => {
      if (open !== key) return;
      open = null;
      changed({ save: false });
    }, 0);
  });
  return box;
}
