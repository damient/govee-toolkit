// The panel of Edit mode, on the right of the grid: the actions and the items that no other pad of the grid plays.

import { type Catalog, type Item, itemsOf, sameTarget } from "./items.ts";
import { type Target, carryItem, dropZone } from "./drag.ts";
import type { Grid, PadKind } from "../../core/live.ts";
import { type Key, t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";

export interface PanelHooks {
  /** Put `target` in the selected cell, or in the first empty cell. */
  place: (target: Target) => void;
  /** Empty the cell `at`. */
  clear: (at: number) => void;
}

const SECTIONS: readonly [PadKind, Key][] = [
  ["action", "live.section.actions"],
  ["basic", "library.scenes"],
  ["stage", "live.section.stage"],
  ["track", "library.tracks"],
];

function row(item: Item, current: boolean, place: (target: Target) => void): HTMLLIElement {
  const li = element("li", "");
  const node = element("button", "live-pick-item");
  node.type = "button";
  node.draggable = true;
  if (current) node.setAttribute("aria-current", "true");
  const art = element("span", "live-pick-art");
  art.append(item.art());
  const text = element("span", "live-pick-text");
  text.append(element("span", "live-pick-name", item.name), element("span", "live-pick-meta", item.meta));
  node.append(art, text);
  node.addEventListener("click", () => {
    place(item.target);
  });
  node.addEventListener("dragstart", (event) => {
    carryItem(event, item.target);
  });
  li.append(node);
  return li;
}

function sections(catalog: Catalog, grid: Grid, selected: number | null, place: (target: Target) => void): HTMLElement[] {
  const used = grid.pads.filter((pad) => pad.at !== selected);
  const mine = grid.pads.find((pad) => pad.at === selected) ?? null;
  return SECTIONS.flatMap(([kind, label]) => {
    const items = itemsOf(catalog, kind).filter((item) => !used.some((pad) => sameTarget(pad, item.target)));
    if (items.length === 0) return [];
    const list = element("ul", "live-pick-list");
    list.append(...items.map((item) => row(item, mine !== null && sameTarget(mine, item.target), place)));
    const section = element("section", "live-pick-section");
    section.append(element("h3", "library-heading", t(label)), list);
    return [section];
  });
}

/** The panel. A pad dropped on it leaves its cell. */
export function itemPanel(catalog: Catalog, grid: Grid, selected: number | null, hooks: PanelHooks): HTMLElement {
  const panel = element("aside", "live-panel");
  panel.setAttribute("aria-label", t("nav.library"));
  const top = element("header", "live-panel-head");
  top.append(element("h2", "section-title", t("nav.library")));
  const body = element("div", "live-panel-body");
  const parts = sections(catalog, grid, selected, hooks.place);
  const none = itemsOf(catalog, "basic").length + itemsOf(catalog, "stage").length + itemsOf(catalog, "track").length === 0;
  if (parts.length === 0) parts.push(element("p", "library-none", t(none ? "live.pick.none" : "live.panel.used")));
  body.append(...parts);
  panel.append(top, body);
  dropZone(panel, false, (carried) => {
    if ("cell" in carried) hooks.clear(carried.cell);
  });
  return panel;
}
