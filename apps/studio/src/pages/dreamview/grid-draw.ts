// The drawing of the grid: the frame of the screen, the cells of each light, the lines and the box of a drag.

import type { Cell } from "../../core/dreamview.ts";
import type { Box } from "./grid-fill.ts";
import type { Thumbnail } from "../../core/dreamview-live.ts";

/** A cell narrower than this shows no zone number, in CSS pixels. */
const LABEL_MIN = 22;

const frame = document.createElement("canvas");

/** Copy the RGB8 frame into `frame`, as RGBA. */
function load(thumb: Thumbnail): void {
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
  /** The light that the brush paints with: its cells show stronger. */
  device: string;
  box: Box | null;
}

const label = (cell: Cell): string =>
  cell.from === cell.to ? String(cell.from + 1) : `${String(cell.from + 1)}-${String(cell.to + 1)}`;

function cellsOf(context: CanvasRenderingContext2D, scene: Scene, w: number, h: number): void {
  const [cw, ch] = [w / scene.cols, h / scene.rows];
  context.font = `500 ${String(Math.max(9, Math.min(12, ch / 2.6)))}px "IBM Plex Mono", monospace`;
  context.textAlign = "center";
  context.textBaseline = "middle";
  for (const cell of scene.cells) {
    context.globalAlpha = cell.device === scene.device ? 0.6 : 0.35;
    context.fillStyle = scene.colorOf(cell.device);
    context.fillRect(cell.col * cw, cell.row * ch, cw, ch);
    if (cw < LABEL_MIN) continue;
    context.globalAlpha = 1;
    context.fillStyle = "#fff";
    context.fillText(label(cell), (cell.col + 0.5) * cw, (cell.row + 0.5) * ch, cw - 2);
  }
  context.globalAlpha = 1;
}

function lines(context: CanvasRenderingContext2D, scene: Scene, w: number, h: number): void {
  context.strokeStyle = "rgb(255 255 255 / 22%)";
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
  context.fillStyle = "#0a0d14";
  context.fillRect(0, 0, w, h);
  if (scene.thumb !== null) {
    load(scene.thumb);
    context.globalAlpha = 0.75;
    context.drawImage(frame, 0, 0, w, h);
    context.globalAlpha = 1;
  }
  cellsOf(context, scene, w, h);
  lines(context, scene, w, h);
  if (scene.box !== null) {
    const [cw, ch] = [w / scene.cols, h / scene.rows];
    context.strokeStyle = "#ff3d00";
    context.lineWidth = 2;
    const { col0, row0, col1, row1 } = scene.box;
    context.strokeRect(col0 * cw + 1, row0 * ch + 1, (col1 - col0 + 1) * cw - 2, (row1 - row0 + 1) * ch - 2);
  }
}
