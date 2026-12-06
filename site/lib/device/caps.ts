// "What you can do with it": the capabilities of the device file, in four
// groups. A group shows where the device file declares one of its parts. Each
// card draws its effect in CSS: the zone card takes the grid or the zone count
// of the model.

import { MODES } from "../config.ts";
import { escapeHtml } from "../html.ts";
import type { T } from "../locales.ts";
import type { Device } from "../types.ts";

// The effect draws a sample of the zones, not each one: a grid draws at most
// this many columns and rows, and a strip at most this many cells.
const GRID_COLS = 10;
const GRID_ROWS = 5;
const STRIP_MAX = 12;

/** The cells of a zone effect: the grid where one zone is one LED, else a strip. */
function cells(d: Device, paint: (col: number, row: number, cols: number, rows: number) => string): string {
  const seg = d.capabilities?.segments;
  const grid = d.measurements?.segment_grid;
  const isGrid = Array.isArray(grid) && grid.length === 2 && typeof grid[0] === "number" && typeof grid[1] === "number"
    && (seg?.count ?? 0) === grid[0] * grid[1];
  const cols = isGrid ? Math.min(Number(grid[0]), GRID_COLS) : Math.min(Math.max(seg?.count ?? STRIP_MAX, 1), STRIP_MAX);
  const rows = isGrid ? Math.min(Number(grid[1]), GRID_ROWS) : 1;
  const out: string[] = [];
  for (let row = 0; row < rows; row += 1) {
    for (let col = 0; col < cols; col += 1) out.push(`<span style="${paint(col, row, cols, rows)}"></span>`);
  }
  return `<div class="device-fx-cells" style="--cols:${cols};--rows:${rows}">${out.join("")}</div>`;
}

const bars = (n: number, klass: string): string =>
  Array.from({ length: n }, (_, at) => `<span class="${klass}" style="--i:${at}"></span>`).join("");

const hasRole = (d: Device, role: string): boolean =>
  MODES.some((mode) => Object.values(d.commands?.[mode] ?? {}).some((command) => command.role === role));

interface Card {
  kind: string;
  title: string;
  text: string;
  art: string;
}

function basics(d: Device, t: T): Card | null {
  const caps = d.capabilities ?? {};
  const power = "power" in caps;
  const dim = "brightness" in caps;
  if (!power && !dim) return null;
  const text = t(power && dim ? "model.cap_basics" : power ? "model.cap_power" : "model.cap_brightness");
  // With brightness, the bulb also dims and brightens between the off steps.
  const art = power
    ? `<span class="device-fx-bulb${dim ? " device-fx-bulb-dim" : ""}"></span>`
    : `<div class="device-fx-steps">${bars(7, "device-fx-step")}</div>`;
  return { kind: "basics", title: t("model.group_basics"), text, art };
}

function colors(d: Device, t: T): Card | null {
  const caps = d.capabilities ?? {};
  const color = "color" in caps;
  const white = "colortemp" in caps;
  if (!color && !white) return null;
  const text = t(color && white ? "model.cap_colors" : color ? "model.cap_color" : "model.cap_colortemp");
  const art = `${color ? '<span class="device-fx-wheel"></span>' : ""}${white ? '<span class="device-fx-white"></span>' : ""}`;
  return { kind: "colors", title: t("model.group_colors"), text, art };
}

function music(d: Device, t: T): Card | null {
  if (!("music" in (d.capabilities ?? {}))) return null;
  const scenes = hasRole(d, "scene");
  return {
    kind: "music",
    title: t(scenes ? "model.group_scenes_music" : "model.group_music"),
    text: t(scenes ? "model.cap_scenes_music" : "model.cap_music"),
    art: `<div class="device-fx-eq">${bars(9, "device-fx-bar")}</div>`,
  };
}

function segments(d: Device, t: T): Card | null {
  if (!("segments" in (d.capabilities ?? {}))) return null;
  const draw = hasRole(d, "draw");
  return {
    kind: "segments",
    title: t(draw ? "model.group_segments_draw" : "model.group_segments"),
    text: t(draw ? "model.cap_segments_draw" : "model.cap_segments"),
    art: cells(d, (col, row, cols, rows) => `--h:${Math.round(((col / cols) + (row / rows) / 3) * 300)}`),
  };
}

/** Four cards at most: basics, colors, music, segments. Empty where the device
 * file declares no capability. */
export function cards(d: Device, t: T): string {
  const list = [basics(d, t), colors(d, t), music(d, t), segments(d, t)]
    .filter((card): card is Card => card !== null)
    .map((card) => `<div class="device-card">
          <div class="device-card-art device-art-${card.kind}" aria-hidden="true">${card.art}</div>
          <div class="device-card-text"><h3>${escapeHtml(card.title)}</h3><p>${escapeHtml(card.text)}</p></div>
        </div>`);
  if (list.length === 0) return "";
  return `<section class="device-block">
      <h2>${escapeHtml(t("model.do_title"))}</h2>
      <div class="device-cards">
        ${list.join("\n        ")}
      </div>
    </section>`;
}
