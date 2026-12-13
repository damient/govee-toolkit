// The grid of the Screen mode: the user picks a light and its zones on a strip, then drags a box on the screen.

import { type Box, type Brush, type History, boxOf, erase, history, place, reverse, side, trim } from "./grid-fill.ts";
import { REDO, UNDO } from "../../components/icon/icon.ts";
import { type Strips, type Zone, strips } from "./grid-strips.ts";
import { type Tool, sides } from "./grid-tools.ts";
import { button, iconButton } from "../../components/button/button.ts";
import { changed, errorLine, model } from "./model.ts";
import { element, typing } from "../../core/dom.ts";
import { onCount, zoneCount } from "./lights.ts";
import type { Cell } from "../../core/dreamview.ts";
import type { Lamp } from "./screen.ts";
import type { Thumbnail } from "../../core/dreamview-live.ts";
import { draw } from "./grid-draw.ts";
import { seg } from "../../components/seg/seg.ts";
import { status } from "../../core/control.ts";
import { t } from "../../core/i18n.ts";
import { onTheme } from "../../core/theme.ts";

/** The color of each light, by its place in the list. A cell of a light that is not in the list is gray. */
const COLORS = ["#00c2b5", "#7c5cff", "#ff8a00", "#22c55e", "#ff4f9a", "#3b82f6", "#eab308", "#ef4444"];
const ORPHAN = "#8a8996";

/** The zone count that a light status gave, by device ID. */
const known = new Map<string, number>();

let thumb: Thumbnail | null = null;
let redraw = (): void => {};
let resized = (): void => {};

/** Drop the cells that a new size of the grid leaves out, as one step of undo. */
export function gridResized(): void {
  resized();
}

/** Show the newest frame of the screen under the grid. */
export function showScreen(next: Thumbnail | null): void {
  thumb = next;
  redraw();
}

const colorOf =
  (lamps: Lamp[]) =>
  (device: string): string => {
    const index = lamps.findIndex((lamp) => lamp.id === device);
    return index < 0 ? ORPHAN : (COLORS[index % COLORS.length] ?? ORPHAN);
  };

function zones(id: string): number | undefined {
  return zoneCount(id) ?? known.get(id);
}

/** Read the zone count of `id` from its status when the preview gave none. */
function learn(id: string, done: () => void): void {
  if (zones(id) !== undefined) return;
  status(id).then(
    (state) => {
      const count = state?.features.segments;
      if (count !== null && count !== undefined) {
        known.set(id, count);
        done();
      }
    },
    () => null,
  );
}

function cellAt(canvas: HTMLCanvasElement, event: PointerEvent): [number, number] {
  const grid = model().screen.grid;
  const rect = canvas.getBoundingClientRect();
  const col = Math.floor(((event.clientX - rect.left) / rect.width) * grid.cols);
  const row = Math.floor(((event.clientY - rect.top) / rect.height) * grid.rows);
  return [Math.max(0, Math.min(grid.cols - 1, col)), Math.max(0, Math.min(grid.rows - 1, row))];
}

/** The state of one editor: the brush, the tool, the history and what the pointer is over. */
interface Editor {
  lamps: Lamp[];
  brush: Brush;
  past: History;
  tool: Tool;
  /** The zone under the pointer on a strip: its cells get a frame. */
  zone: Zone | null;
  list: Strips | null;
  undo: HTMLButtonElement;
  redo: HTMLButtonElement;
  /** The tools that act on the picked light: hidden while no light is picked. */
  lightTools: HTMLElement[];
}

function show(editor: Editor): void {
  for (const node of editor.lightTools) node.hidden = editor.brush.device === "";
  const can = editor.past.can();
  editor.undo.disabled = !can.undo;
  editor.redo.disabled = !can.redo;
  redraw();
}

function store(editor: Editor, cells: Cell[]): void {
  const grid = model().screen.grid;
  grid.cells = trim(cells, grid.cols, grid.rows);
  changed();
  editor.list?.update();
  show(editor);
}

/** Replace the cells, and keep the cells before for undo. */
function commit(editor: Editor, cells: Cell[]): void {
  const now = model().screen.grid.cells;
  if (JSON.stringify(cells) !== JSON.stringify(now)) editor.past.push(now);
  store(editor, cells);
}

function back(editor: Editor, step: (now: Cell[]) => Cell[] | null): void {
  const next = step(model().screen.grid.cells);
  if (next !== null) store(editor, next);
}

const covers = (zone: Zone | null, cell: Cell): boolean =>
  zone !== null && cell.device === zone.device && zone.zone >= cell.from && zone.zone <= cell.to;

function surface(editor: Editor): HTMLCanvasElement {
  const canvas = element("canvas", "dreamview-canvas");
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", t("dreamview.grid"));
  const grid = model().screen.grid;
  const color = colorOf(editor.lamps);
  let start: [number, number] | null = null;
  let box: Box | null = null;
  let over: Cell | null = null;
  redraw = (): void => {
    const aspect = String(thumb === null ? 16 / 9 : thumb.width / Math.max(1, thumb.height));
    canvas.style.aspectRatio = aspect;
    // The CSS caps the width so that the canvas fits the height of the block.
    canvas.style.setProperty("--aspect", aspect);
    const { zone } = editor;
    const scene = { thumb, cols: grid.cols, rows: grid.rows, cells: grid.cells, colorOf: color, box };
    draw(canvas, { ...scene, device: editor.brush.device, marked: (cell) => covers(zone, cell) });
  };
  canvas.addEventListener("pointerdown", (event) => {
    canvas.setPointerCapture(event.pointerId);
    start = cellAt(canvas, event);
    box = boxOf(...start, ...start);
    redraw();
  });
  canvas.addEventListener("pointermove", (event) => {
    const [col, row] = cellAt(canvas, event);
    const shown = (cell: Cell): boolean => editor.brush.device === "" || cell.device === editor.brush.device;
    const cell = grid.cells.find((item) => item.col === col && item.row === row && shown(item)) ?? null;
    if (cell !== over) hover(editor, (over = cell));
    if (start === null) return;
    box = boxOf(...start, col, row);
    redraw();
  });
  const end = (): void => {
    if (box !== null) drop(editor, box);
    [start, box] = [null, null];
    redraw();
  };
  canvas.addEventListener("pointerup", end);
  canvas.addEventListener("pointercancel", end);
  canvas.addEventListener("pointerleave", () => {
    hover(editor, (over = null));
  });
  return canvas;
}

function hover(editor: Editor, cell: Cell | null): void {
  editor.list?.mark(cell?.device ?? null, cell?.from, cell?.to);
  show(editor);
}

/** Apply the tool to the box of a drag. */
function drop(editor: Editor, box: Box): void {
  const cells = model().screen.grid.cells;
  if (editor.tool === "erase") commit(editor, erase(cells, box, editor.brush.device));
  else if (editor.brush.device !== "") commit(editor, place(cells, editor.brush, box));
}

function shortcuts(editor: Editor, signal: AbortSignal): void {
  const keys = (event: KeyboardEvent): void => {
    if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== "z" || typing(event)) return;
    event.preventDefault();
    back(editor, event.shiftKey ? editor.past.redo : editor.past.undo);
  };
  document.addEventListener("keydown", keys, { signal });
  editor.undo.addEventListener("click", () => {
    back(editor, editor.past.undo);
  });
  editor.redo.addEventListener("click", () => {
    back(editor, editor.past.redo);
  });
}

function toolbar(editor: Editor): HTMLElement {
  const grid = model().screen.grid;
  const { brush } = editor;
  const tools = seg<Tool>({
    label: t("dreamview.grid.tool"),
    choices: [
      { value: "place", label: t("dreamview.grid.place") },
      { value: "erase", label: t("dreamview.grid.erase") },
    ],
    value: editor.tool,
    change: (value) => {
      editor.tool = value;
      show(editor);
    },
  });
  const turn = button(t("dreamview.grid.reverse"));
  turn.addEventListener("click", () => {
    Object.assign(brush, { from: brush.to, to: brush.from });
    commit(editor, reverse(grid.cells, brush));
  });
  const clear = button(t("dreamview.grid.clear"));
  clear.addEventListener("click", () => {
    commit(editor, []);
  });
  const along = sides((edge) => {
    if (brush.device !== "") commit(editor, side(grid.cells, brush, edge, grid.cols, grid.rows));
  });
  const steps = element("span", "dreamview-history");
  steps.append(editor.undo, editor.redo);
  const bar = element("div", "dreamview-tools");
  editor.lightTools = [along, turn];
  bar.append(steps, tools.node, along, turn, clear);
  return bar;
}

function lampList(editor: Editor): Strips {
  const { brush } = editor;
  const list = strips({
    lamps: editor.lamps,
    brush,
    cells: () => model().screen.grid.cells,
    colorOf: colorOf(editor.lamps),
    zones,
    picked: () => {
      list.paint();
      show(editor);
      if (brush.device !== "") learn(brush.device, list.update);
    },
    hovered: (zone) => {
      editor.zone = zone;
      show(editor);
    },
  });
  return list;
}

/** Give the brush every zone of its light once the count is known. A brush on one zone was set before the count. */
function fullRange(editor: Editor): void {
  const { brush } = editor;
  const count = zones(brush.device);
  if (count !== undefined && brush.from === brush.to) Object.assign(brush, { from: 0, to: Math.max(0, count - 1) });
  editor.list?.update();
  show(editor);
}

/** The grid, its tools and the strips of the lights. `signal` ends the shortcuts of undo and redo. */
export function gridEditor(lamps: Lamp[], signal: AbortSignal): HTMLElement {
  const editor: Editor = {
    lamps,
    brush: { device: "", from: 0, to: 0 },
    past: history(),
    tool: "place",
    zone: null,
    list: null,
    undo: iconButton(UNDO, t("dreamview.grid.undo")),
    redo: iconButton(REDO, t("dreamview.grid.redo")),
    lightTools: [],
  };
  shortcuts(editor, signal);
  resized = (): void => {
    const grid = model().screen.grid;
    commit(editor, trim(grid.cells, grid.cols, grid.rows));
  };
  editor.list = lampList(editor);
  const canvas = surface(editor);
  new ResizeObserver(() => {
    redraw();
  }).observe(canvas);
  // The closure holds the canvas and the editor: drop it with the page.
  signal.addEventListener("abort", () => {
    redraw = (): void => {};
  });
  onTheme(() => {
    redraw();
  }, signal);
  onCount((id) => {
    if (id === editor.brush.device) fullRange(editor);
    else editor.list?.update();
  });
  const box = element("div", "dreamview-grid");
  const card = element("div", "dreamview-grid-card");
  card.append(toolbar(editor), errorLine("cells"), editor.list.node);
  box.append(canvas, card);
  show(editor);
  return box;
}
