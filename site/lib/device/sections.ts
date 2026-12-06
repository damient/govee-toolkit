// The middle of the model page: the facts of the model, and how to set it
// up. A block that the catalog cannot fill is left out.

import { joined } from "./facts.ts";
import { reached } from "../devices.ts";
import { escapeHtml } from "../html.ts";
import { cardIcons } from "../icons.ts";
import type { T } from "../locales.ts";
import type { Device, Range } from "../types.ts";

const kelvin = (d: Device): Range | null => d.capabilities?.colortemp?.range_kelvin ?? null;

const onePerLed = (d: Device): boolean => {
  const seg = d.capabilities?.segments;
  return (seg?.count ?? 0) > 0 && seg?.count === seg?.native_pixels;
};

function lightValue(d: Device, t: T): string | null {
  const caps = d.capabilities ?? {};
  const range = kelvin(d);
  const white = range === null ? "" : ` (${t("model.kelvin", { low: range[0], high: range[1] })})`;
  if ("color" in caps && "colortemp" in caps) return `${t("model.light_both")}${white}`;
  if ("color" in caps) return t("model.light_color");
  if ("colortemp" in caps) return `${t("model.light_white")}${white}`;
  return null;
}

function ledValue(d: Device, t: T): string | null {
  const seg = d.capabilities?.segments;
  const grid = d.measurements?.segment_grid;
  const parts: string[] = [];
  if (onePerLed(d) && Array.isArray(grid) && grid.length === 2) {
    parts.push(t("model.grid", { cols: String(grid[0]), rows: String(grid[1]) }));
  } else if ((seg?.count ?? 0) > 0) {
    parts.push(t("model.zones", { count: seg?.count ?? 0 }));
  }
  if ((seg?.native_pixels ?? 0) > 0) parts.push(t("model.pixels", { count: seg?.native_pixels ?? 0 }));
  return parts.length > 0 ? parts.join(", ") : null;
}

/** The facts of the catalog, as a list of terms. */
export function glance(d: Device, t: T): string {
  const paths = reached(d).map((m) => t(`model.path_${m}`));
  const personalities = d.dmx?.personalities?.length ?? 0;
  const rows: [string, string | null][] = [
    ["SKU", d.sku],
    [t("model.type"), d.category === undefined ? null : t.category(d.category)],
    [t("model.light"), lightValue(d, t)],
    [t("model.leds"), ledValue(d, t)],
    [t("model.connects"), paths.length > 0 ? joined(paths, t) : null],
    ["DMX", personalities > 0 ? t("model.dmx_sizes", { count: personalities }) : null],
  ];
  const items = rows
    .filter((row): row is [string, string] => row[1] !== null)
    .map(([term, value]) => `<div><dt>${escapeHtml(term)}</dt><dd>${escapeHtml(value)}</dd></div>`);
  if (items.length === 0) return "";
  return `<div class="device-col">
        <h2>${escapeHtml(t("model.glance"))}</h2>
        <dl class="device-facts">${items.join("")}</dl>
      </div>`;
}

const step = (at: number, mark: string, text: string, more = ""): string => `<li class="device-stepcard">
            <div class="device-stephead"><span class="device-step" aria-hidden="true">${at}</span>${mark}</div>
            <p>${text}</p>${more}
          </li>`;

/** Three steps, for the first mode that reaches the model. Empty where no
 * mode reaches it. */
export function setupPane(d: Device, t: T): string {
  const mode = reached(d)[0];
  if (mode === undefined) return "";
  const icons = cardIcons();
  const download = `<a class="device-steplink" href="{{base}}studio/#get">${escapeHtml(t("model.download"))}</a>`;
  const steps = [
    step(1, icons[`mode_icon.${mode}`] ?? "", t(`model.setup_${mode}`)),
    step(2, icons["card_icon.download"] ?? "", t("model.setup_studio"), download),
    step(3, icons["card_icon.check"] ?? "", t("model.setup_found")),
  ];
  return `<div class="device-setup">
          <h2>${escapeHtml(t("model.setup_title"))}</h2>
          <ol class="device-stepcards">
          ${steps.join("\n          ")}
          </ol>
        </div>`;
}
