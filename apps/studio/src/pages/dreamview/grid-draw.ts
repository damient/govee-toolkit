// The drawing of the grid: the frame of the screen, the cells of each light, the lines, the marked cells and the box of a drag.

import type { Cell } from "../../core/dreamview.ts";
import type { Box } from "./grid-fill.ts";
import type { Thumbnail } from "../../core/dreamview-live.ts";

const frame = document.createElement("canvas");
/** The thumbnail that `frame` holds: a redraw with no new frame copies nothing. */
let loaded: Thumbnail | null = null;

/** Copy the RGB8 frame into `frame`, as RGBA. */
function load(thumb: Thumbnail): void {
  if (thumb === loaded) return;
  loaded = thumb;
  if (frame.width !== thumb.width || frame.height !== thumb.height) {
    frame.width = thumb.width;
    frame.height = thumb.height;
  }
  const context = frame.getContext("2d");
  if (context === null) return;
  const image = context.createImageData(thumb.width, thumb.height);
  const count = thumb.width * thumb.height;
  for (let pixel = 0; pixel < count; pixel += 1) {
    image.data[pixel * 4] = thumb.rgb[pixel * 3] ?? 0;
    image.data[pixel * 4 + 1] = thumb.rgb[pixel * 3 + 1] ?? 0;
    image.data[pixel * 4 + 2] = thumb.rgb[pixel * 3 + 2] ?? 0;
    image.data[pixel * 4 + 3] = 255;
  }
  context.putImageData(image, 0, 0);
}

export interface Scene {
  thumb: Thumbnail | null;
  cols: number;
  rows: number;
  cells: Cell[];
  /** The color of the cells of each light. */
  colorOf: (device: string) => string;
  /** The light that the brush places. Empty: every light shows. Else the other lights show faded, with no zone numbers. */
  device: string;
  box: Box | null;
  /** The cells that the zone under the pointer feeds: they get a frame. */
  marked: (cell: Cell) => boolean;
}

/** A cell narrower than this shows no zone number, in CSS pixels. */
const LABEL_MIN = 18;

const label = (cell: Cell): string =>
  cell.from === cell.to ? String(cell.from + 1) : `${String(cell.from + 1)}-${String(cell.to + 1)}`;

/** The alpha of the cells of the other lights while one light is picked. */
const FADED = 0.15;

const LINE_ALPHA = 0.22;

function cellsOf(context: CanvasRenderingContext2D, scene: Scene, ink: string, w: number, h: number): void {
  const [cw, ch] = [w / scene.cols, h / scene.rows];
  const shown = scene.cells.filter((cell) => scene.device === "" || cell.device === scene.device);
  // Drawn first, so that the cells of the picked light cover them.
  context.globalAlpha = FADED;
  for (const cell of scene.cells) {
    if (scene.device === "" || cell.device === scene.device) continue;
    context.fillStyle = scene.colorOf(cell.device);
    context.fillRect(cell.col * cw, cell.row * ch, cw, ch);
  }
  context.globalAlpha = 0.6;
  for (const cell of shown) {
    context.fillStyle = scene.colorOf(cell.device);
    context.fillRect(cell.col * cw, cell.row * ch, cw, ch);
  }
  context.globalAlpha = 1;
  context.font = `500 ${String(Math.max(9, Math.min(12, ch / 2.6)))}px "IBM Plex Mono", monospace`;
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.fillStyle = ink;
  for (const cell of shown) {
    if (cw >= LABEL_MIN) context.fillText(label(cell), (cell.col + 0.5) * cw, (cell.row + 0.5) * ch, cw - 2);
  }
  context.strokeStyle = ink;
  context.lineWidth = 2;
  for (const cell of shown) {
    if (scene.marked(cell)) context.strokeRect(cell.col * cw + 1, cell.row * ch + 1, cw - 2, ch - 2);
  }
}

function lines(context: CanvasRenderingContext2D, scene: Scene, ink: string, w: number, h: number): void {
  context.strokeStyle = ink;
  context.globalAlpha = LINE_ALPHA;
  context.lineWidth = 1;
  context.beginPath();
  for (let col = 1; col < scene.cols; col += 1) {
    const x = Math.round((col * w) / scene.cols) + 0.5;
    context.moveTo(x, 0);
    context.lineTo(x, h);
  }
  for (let row = 1; row < scene.rows; row += 1) {
    const y = Math.round((row * h) / scene.rows) + 0.5;
    context.moveTo(0, y);
    context.lineTo(w, y);
  }
  context.stroke();
  context.globalAlpha = 1;
}

/** Draw `scene` over the whole of `canvas`, at the pixel ratio of the screen. */
export function draw(canvas: HTMLCanvasElement, scene: Scene): void {
  const ratio = devicePixelRatio;
  const [w, h] = [canvas.clientWidth, canvas.clientHeight];
  if (w === 0 || h === 0) return;
  if (canvas.width !== Math.round(w * ratio) || canvas.height !== Math.round(h * ratio)) {
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
  }
  const context = canvas.getContext("2d");
  if (context === null) return;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  // `.dreamview-canvas` gives the colors of the theme: the background, and the ink of the numbers and the lines.
  const style = getComputedStyle(canvas);
  const ink = style.color;
  context.fillStyle = style.backgroundColor;
  context.fillRect(0, 0, w, h);
  if (scene.thumb !== null) {
    load(scene.thumb);
    context.globalAlpha = 0.75;
    context.drawImage(frame, 0, 0, w, h);
    context.globalAlpha = 1;
  }
  cellsOf(context, scene, ink, w, h);
  lines(context, scene, ink, w, h);
  if (scene.box !== null) {
    const [cw, ch] = [w / scene.cols, h / scene.rows];
    context.strokeStyle = "#ff3d00";
    context.lineWidth = 2;
    const { col0, row0, col1, row1 } = scene.box;
    context.strokeRect(col0 * cw + 1, row0 * ch + 1, (col1 - col0 + 1) * cw - 2, (row1 - row0 + 1) * ch - 2);
  }
}
