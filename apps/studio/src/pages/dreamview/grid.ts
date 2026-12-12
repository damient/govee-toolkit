// The grid of the Screen mode: the user picks a light and a zone range, then paints the cells of the screen.

import { type Brush, type Box, boxOf, erase, paint, spread, trim } from "./grid-fill.ts";
import { LIMITS } from "../../core/dreamview.ts";
import { changed, errorLine, model } from "./model.ts";
import { draw } from "./grid-draw.ts";
import type { Lamp } from "./screen.ts";
import type { Thumbnail } from "../../core/dreamview-live.ts";
import { TRASH } from "../../components/icon/icon.ts";
import { element } from "../../core/dom.ts";
import { help } from "../../components/help/help.ts";
import { iconButton } from "../../components/button/button.ts";
import { option, select } from "./fields.ts";
import { seg } from "../../components/seg/seg.ts";
import { status } from "../../core/control.ts";
import { t } from "../../core/i18n.ts";
import { onCount, zoneCount } from "./lights.ts";

type Tool = "paint" | "box" | "erase";

/** The zone count that a light status gave, by device ID. */
const known = new Map<string, number>();

let thumb: Thumbnail | null = null;
let redraw = (): void => {};

/** Show the newest frame of the screen under the grid. */
export function showScreen(next: Thumbnail | null): void {
  thumb = next;
  redraw();
}

const colorOf =
  (lamps: Lamp[]) =>
  (device: string): string => {
    const index = lamps.findIndex((lamp) => lamp.id === device);
    return `hsl(${String(((index < 0 ? lamps.length : index) * 67 + 15) % 360)} 85% 55%)`;
  };

function zones(id: string): number | undefined {
  return zoneCount(id) ?? known.get(id);
}

function numberField(label: string, value: number, change: (value: number) => void): HTMLInputElement {
  const input = element("input", "dreamview-number");
  input.type = "number";
  input.min = "1";
  input.step = "1";
  input.value = String(value);
  input.setAttribute("aria-label", label);
  input.addEventListener("change", () => {
    change(Math.round(Number(input.value)));
  });
  return input;
}

function sizeFields(): HTMLElement {
  const grid = model().screen.grid;
  const box = element("span", "dreamview-size");
  const resize = (cols: number, rows: number): void => {
    grid.cols = Math.max(LIMITS.cols[0], Math.min(LIMITS.cols[1], cols));
    grid.rows = Math.max(LIMITS.rows[0], Math.min(LIMITS.rows[1], rows));
    grid.cells = trim(grid.cells, grid.cols, grid.rows);
    changed();
    redraw();
  };
  const cols = numberField(t("dreamview.grid.cols"), grid.cols, (value) => {
    resize(value, grid.rows);
    cols.value = String(grid.cols);
  });
  const rows = numberField(t("dreamview.grid.rows"), grid.rows, (value) => {
    resize(grid.cols, value);
    rows.value = String(grid.rows);
  });
  cols.max = String(LIMITS.cols[1]);
  rows.max = String(LIMITS.rows[1]);
  box.append(cols, " × ", rows, errorLine("cols"), errorLine("rows"));
  return box;
}

function brushFields(lamps: Lamp[], brush: Brush, update: () => void): HTMLElement {
  const box = element("span", "dreamview-brush");
  const from = numberField(t("dreamview.grid.from"), brush.from + 1, (value) => {
    brush.from = Math.max(0, value - 1);
    update();
  });
  const to = numberField(t("dreamview.grid.to"), brush.to + 1, (value) => {
    brush.to = Math.max(0, value - 1);
    update();
  });
  const bound = (): void => {
    const count = zones(brush.device);
    for (const input of [from, to]) input.max = count === undefined ? "" : String(count);
    if (count !== undefined) {
      brush.from = Math.min(brush.from, count - 1);
      brush.to = Math.min(brush.to, count - 1);
    }
    from.value = String(brush.from + 1);
    to.value = String(brush.to + 1);
  };
  const light = select(
    t("dreamview.grid.light"),
    lamps.map((lamp) => option(lamp.id, lamp.name)),
    brush.device,
    (id) => {
      brush.device = id;
      brush.from = 0;
      brush.to = Math.max(0, (zones(id) ?? 1) - 1);
      bound();
      update();
      learn(id, () => {
        if (brush.device !== id) return;
        brush.to = Math.max(0, (zones(id) ?? 1) - 1);
        bound();
      });
    },
  );
  bound();
  // A count that comes after the brush: a brush on one zone takes them all.
  onCount((id) => {
    if (id !== brush.device || brush.from !== brush.to) return;
    brush.from = 0;
    brush.to = Math.max(0, (zones(id) ?? 1) - 1);
    bound();
  });
  box.append(light, element("span", "dreamview-label", t("dreamview.grid.zones")), from, "-", to);
  return box;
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

function applyTool(kind: Tool, brush: Brush, area: Box): void {
  const grid = model().screen.grid;
  if (kind === "erase") grid.cells = erase(grid.cells, area);
  else if (brush.device !== "") grid.cells = kind === "box" ? spread(grid.cells, brush, area) : paint(grid.cells, brush, area);
  changed();
}

function surface(brush: Brush, tool: () => Tool, lamps: Lamp[]): HTMLCanvasElement {
  const canvas = element("canvas", "dreamview-canvas");
  canvas.setAttribute("role", "img");
  canvas.setAttribute("aria-label", t("dreamview.grid"));
  const grid = model().screen.grid;
  let start: [number, number] | null = null;
  let box: Box | null = null;
  redraw = (): void => {
    const shape = thumb === null ? 16 / 9 : thumb.width / Math.max(1, thumb.height);
    canvas.style.aspectRatio = String(shape);
    draw(canvas, {
      thumb,
      cols: grid.cols,
      rows: grid.rows,
      cells: grid.cells,
      colorOf: colorOf(lamps),
      device: brush.device,
      box,
    });
  };
  const apply = (area: Box): void => {
    applyTool(tool(), brush, area);
  };
  canvas.addEventListener("pointerdown", (event) => {
    canvas.setPointerCapture(event.pointerId);
    start = cellAt(canvas, event);
    box = boxOf(...start, ...start);
    if (tool() !== "box") apply(box);
    redraw();
  });
  canvas.addEventListener("pointermove", (event) => {
    if (start === null) return;
    const [col, row] = cellAt(canvas, event);
    box = tool() === "box" ? boxOf(...start, col, row) : boxOf(col, row, col, row);
    if (tool() !== "box") apply(box);
    redraw();
  });
  const end = (): void => {
    if (start !== null && box !== null && tool() === "box") apply(box);
    start = null;
    box = null;
    redraw();
  };
  canvas.addEventListener("pointerup", end);
  canvas.addEventListener("pointercancel", end);
  return canvas;
}

export function gridEditor(lamps: Lamp[]): HTMLElement {
  const first = lamps[0]?.id ?? "";
  const brush: Brush = { device: first, from: 0, to: Math.max(0, (zones(first) ?? 1) - 1) };
  let tool: Tool = "paint";
  const tools = seg<Tool>({
    label: t("dreamview.grid.tool"),
    choices: [
      { value: "paint", label: t("dreamview.grid.paint") },
      { value: "box", label: t("dreamview.grid.box") },
      { value: "erase", label: t("dreamview.grid.erase") },
    ],
    value: tool,
    change: (value) => {
      tool = value;
    },
  });
  const clear = iconButton(TRASH, t("dreamview.grid.clear"));
  clear.addEventListener("click", () => {
    model().screen.grid.cells = [];
    changed();
    redraw();
  });
  const canvas = surface(brush, () => tool, lamps);
  new ResizeObserver(() => {
    redraw();
  }).observe(canvas);
  const bar = element("div", "dreamview-tools");
  bar.append(
    brushFields(lamps, brush, () => {
      redraw();
    }),
    tools.node,
    sizeFields(),
    help(t("dreamview.grid.help")),
    clear,
  );
  learn(first, () => {
    if (brush.device === first) brush.to = Math.max(0, (zones(first) ?? 1) - 1);
  });
  const box = element("div", "dreamview-grid");
  box.append(bar, canvas, errorLine("cells"));
  return box;
}
