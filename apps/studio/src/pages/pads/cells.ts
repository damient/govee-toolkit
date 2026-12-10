// The cells of a grid: a pad plays in Play mode. In Edit mode, a cell takes a click, a pad or an item.

import { type Catalog, itemOf } from "./items.ts";
import type { Grid, Pad, PadKind } from "../../core/pads.ts";
import { BULB, MUSIC, PAUSE, PLUS, POWER, STAGE, TRASH, icon } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { type Target, carryCell, dropZone } from "./drag.ts";
import { keyName } from "./keys.ts";
import { padState } from "./play.ts";
import { playerState } from "../../shell/player.ts";
import { t } from "../../core/i18n.ts";

export type Mode = "play" | "edit";

export interface Hooks {
  press: (pad: Pad, name: string) => void;
  select: (at: number) => void;
  move: (from: number, to: number) => void;
  place: (at: number, target: Target) => void;
  clear: (at: number) => void;
}

export const SCREENS = [matchMedia("(max-width: 700px)"), matchMedia("(max-width: 1100px)")] as const;
/** The most columns that a phone and a tablet show. A wider grid wraps its cells onto more rows, in their order. */
const CAPS = [3, 5] as const;

function shownColumns(columns: number): number {
  const at = SCREENS.findIndex((screen) => screen.matches);
  return Math.min(columns, at === -1 ? columns : CAPS[at] ?? columns);
}

const KINDS: Record<PadKind, string> = { basic: BULB, stage: STAGE, track: MUSIC, action: POWER };

const MISSING = "M12 8v5M12 16h.01M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z";

function resume(node: HTMLElement, on: boolean): void {
  node.classList.toggle("resume", on);
  const name = node.querySelector(".pads-pad-name");
  if (name !== null) name.textContent = t(on ? "player.play" : "player.pause");
}

export function paintPads(root: HTMLElement, grid: Grid): void {
  for (const node of root.querySelectorAll<HTMLElement>("[data-at]")) {
    const pad = grid.pads.find((item) => String(item.at) === node.dataset["at"]);
    const state = pad === undefined ? null : padState(pad);
    node.classList.toggle("active", state?.active === true);
    node.classList.toggle("playing", state?.playing === true);
    node.classList.toggle("paused", state?.paused === true);
    if (pad?.action === "pause") resume(node, playerState()?.state === "paused");
  }
}

function editable(cell: HTMLElement, at: number, hooks: Hooks, filled: boolean): void {
  cell.addEventListener("click", () => {
    hooks.select(at);
  });
  cell.addEventListener("keydown", (event) => {
    if (event.target !== cell || (event.key !== "Enter" && event.key !== " ")) return;
    event.preventDefault();
    hooks.select(at);
  });
  cell.draggable = filled;
  cell.addEventListener("dragstart", (event) => {
    carryCell(event, at);
    cell.classList.add("dragging");
  });
  cell.addEventListener("dragend", () => {
    cell.classList.remove("dragging");
  });
  dropZone(cell, true, (carried) => {
    if ("item" in carried) hooks.place(at, carried.item);
    else if (carried.cell !== at) hooks.move(carried.cell, at);
  });
}

function emptyCell(at: number, mode: Mode, hooks: Hooks): HTMLElement {
  if (mode === "play") {
    const cell = element("div", "pads-pad empty");
    cell.setAttribute("aria-hidden", "true");
    return cell;
  }
  const cell = element("button", "pads-pad empty");
  cell.type = "button";
  cell.setAttribute("aria-label", t("pads.pad.add"));
  cell.append(icon(PLUS));
  editable(cell, at, hooks, false);
  return cell;
}

function trash(at: number, hooks: Hooks): HTMLButtonElement {
  const node = element("button", "pads-pad-clear");
  node.type = "button";
  node.setAttribute("aria-label", t("pads.pick.clear"));
  node.title = t("pads.pick.clear");
  node.draggable = false;
  node.append(icon(TRASH));
  node.addEventListener("click", (event) => {
    event.stopPropagation();
    hooks.clear(at);
  });
  return node;
}

/** A pad. In Edit mode the cell holds the trash, so it is not a button itself: a button holds no other button. */
function padCell(pad: Pad, catalog: Catalog, grid: Grid, mode: Mode, hooks: Hooks): HTMLElement {
  const item = itemOf(catalog, pad);
  const name = item?.name ?? t("pads.pad.missing");
  const cell = element(mode === "edit" ? "div" : "button", item === null ? "pads-pad missing" : "pads-pad");
  if (cell instanceof HTMLButtonElement) cell.type = "button";
  cell.dataset["at"] = String(pad.at);
  cell.append(item === null ? icon(MISSING) : item.art());
  const text = element("span", "pads-pad-text");
  text.append(element("span", "pads-pad-name", name));
  text.append(element("span", "pads-pad-meta", item === null ? t(`pads.kind.${pad.kind}`) : item.meta));
  const pause = icon(PAUSE);
  pause.classList.add("pads-pad-pause");
  const row = element("span", "pads-pad-row");
  row.append(text);
  cell.append(row, pause);
  const key = keyName(pad.at, grid.columns);
  if (mode === "play" && key !== null) cell.append(element("kbd", "pads-pad-key", key));
  if (mode === "edit") {
    cell.setAttribute("role", "button");
    cell.tabIndex = 0;
    row.append(trash(pad.at, hooks));
    editable(cell, pad.at, hooks, true);
    return cell;
  }
  if (pad.kind !== "action") {
    const kind = icon(KINDS[pad.kind]);
    kind.classList.add("pads-pad-kind");
    row.append(kind);
  }
  cell.addEventListener("click", () => {
    if (item !== null) hooks.press(pad, name);
  });
  return cell;
}

/** The cells of `grid`, row by row. `selected` is the cell that Edit mode selects. */
export function padGrid(grid: Grid, catalog: Catalog, mode: Mode, hooks: Hooks, selected: number | null = null): HTMLElement {
  const root = element("div", `pads-board ${mode}`);
  const cells = grid.columns * grid.rows;
  const columns = shownColumns(grid.columns);
  root.style.setProperty("--columns", String(columns));
  root.style.setProperty("--rows", String(Math.ceil(cells / columns)));
  for (let at = 0; at < cells; at += 1) {
    const pad = grid.pads.find((item) => item.at === at);
    const cell = pad === undefined ? emptyCell(at, mode, hooks) : padCell(pad, catalog, grid, mode, hooks);
    if (at === selected) cell.classList.add("selected");
    root.append(cell);
  }
  paintPads(root, grid);
  return root;
}
