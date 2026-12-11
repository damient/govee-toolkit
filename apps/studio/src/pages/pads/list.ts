import type { Grid } from "../../core/pads.ts";
import { pageIcon } from "../../components/icon/pages.ts";
import { element } from "../../core/dom.ts";
import { intro } from "./intro.ts";
import { linkCard } from "../library/cards.ts";
import { padsHref } from "./paths.ts";

/** The cards of the grids: a click opens one. With no grid, the intro and its Add button. */
export function gridList(grids: Grid[], create: () => void): HTMLElement {
  if (grids.length === 0) return intro(create);
  const list = element("ul", "library-grid");
  list.append(...grids.map((grid) => linkCard(pageIcon("pads"), grid.name, `${String(grid.columns)} × ${String(grid.rows)}`, padsHref(grid.id))));
  return list;
}
