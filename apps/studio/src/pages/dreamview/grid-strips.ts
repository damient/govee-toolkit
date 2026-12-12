// The lights under the grid: one strip of zones per light. A click picks the light, a drag on the strip picks its zones.

import { type Brush, placed } from "./grid-fill.ts";
import type { Cell } from "../../core/dreamview.ts";
import type { Lamp } from "./screen.ts";
import { element } from "../../core/dom.ts";
import { t } from "../../core/i18n.ts";

/** A strip with more zones than this shows no zone number. */
const NUMBERS_MAX = 24;

/** A zone of a light, as the pointer finds it on a strip or on the grid. */
export interface Zone {
  device: string;
  zone: number;
}

export interface StripsSpec {
  lamps: Lamp[];
  brush: Brush;
  cells: () => Cell[];
  colorOf: (device: string) => string;
  /** The zone count of a light, when a status gave it. */
  zones: (device: string) => number | undefined;
  /** The brush changed. */
  picked: () => void;
  /** The pointer is over a zone, or left the strips. */
  hovered: (zone: Zone | null) => void;
}

export interface Strips {
  node: HTMLElement;
  /** Draw the strips again from the cells and the brush. */
  update: () => void;
  /** Show the brush on the strips that are there. A drag on a strip keeps its node. */
  paint: () => void;
  /** Frame the zones `from` to `to` of `device`, or none. */
  mark: (device: string | null, from?: number, to?: number) => void;
}

/** The zone count that a strip shows: the count of the status, else the highest zone that a cell holds. */
function countOf(spec: StripsSpec, device: string): number {
  const known = spec.zones(device);
  if (known !== undefined) return known;
  const used = placed(spec.cells(), device);
  return used.size === 0 ? 0 : Math.max(...used) + 1;
}

/** The zone under the pointer on `strip` of `count` zones. */
function zoneAt(strip: HTMLElement, count: number, event: PointerEvent): number {
  const rect = strip.getBoundingClientRect();
  return Math.max(0, Math.min(count - 1, Math.floor(((event.clientX - rect.left) / rect.width) * count)));
}

function stripOf(spec: StripsSpec, lamp: Lamp, count: number): HTMLElement {
  const strip = element("div", "dreamview-zones");
  strip.setAttribute("aria-hidden", "true");
  const used = placed(spec.cells(), lamp.id);
  const color = spec.colorOf(lamp.id);
  const mine = spec.brush.device === lamp.id;
  const [low, high] = [Math.min(spec.brush.from, spec.brush.to), Math.max(spec.brush.from, spec.brush.to)];
  for (let zone = 0; zone < count; zone += 1) {
    const box = element("i", "", count <= NUMBERS_MAX ? String(zone + 1) : "");
    if (used.has(zone)) {
      box.classList.add("placed");
      box.style.background = color;
    }
    if (mine && zone >= low && zone <= high) box.classList.add("picked");
    strip.append(box);
  }
  let start: number | null = null;
  strip.addEventListener("pointerdown", (event) => {
    strip.setPointerCapture(event.pointerId);
    start = zoneAt(strip, count, event);
    Object.assign(spec.brush, { device: lamp.id, from: start, to: start });
    spec.picked();
  });
  strip.addEventListener("pointermove", (event) => {
    const zone = zoneAt(strip, count, event);
    spec.hovered({ device: lamp.id, zone });
    if (start === null || zone === spec.brush.to) return;
    spec.brush.to = zone;
    spec.picked();
  });
  const end = (): void => {
    start = null;
  };
  strip.addEventListener("pointerup", end);
  strip.addEventListener("pointercancel", end);
  strip.addEventListener("pointerleave", () => {
    spec.hovered(null);
  });
  return strip;
}

function rowOf(spec: StripsSpec, lamp: Lamp): HTMLLIElement {
  const count = countOf(spec, lamp.id);
  const li = element("li", spec.brush.device === lamp.id ? "dreamview-lamp on" : "dreamview-lamp");
  const name = element("button", "dreamview-lamp-name");
  name.type = "button";
  name.setAttribute("aria-pressed", String(spec.brush.device === lamp.id));
  const dot = element("span", "dreamview-dot-color");
  dot.style.background = spec.colorOf(lamp.id);
  name.append(dot, element("span", "grow", lamp.name));
  name.addEventListener("click", () => {
    const again = spec.brush.device === lamp.id;
    Object.assign(spec.brush, { device: again ? "" : lamp.id, from: 0, to: again ? 0 : Math.max(0, count - 1) });
    spec.picked();
  });
  const used = [...placed(spec.cells(), lamp.id)].filter((zone) => zone < count).length;
  const words =
    count === 0
      ? t("dreamview.grid.unknown")
      : t("dreamview.grid.placed", { placed: String(used), total: String(count) });
  const shown = element("span", "dreamview-lamp-count", count === 0 ? words : `${String(used)}/${String(count)}`);
  shown.setAttribute("aria-label", words);
  li.append(name, shown);
  if (count > 0) li.append(stripOf(spec, lamp, count));
  return li;
}

export function strips(spec: StripsSpec): Strips {
  const node = element("ul", "dreamview-lamps");
  const update = (): void => {
    node.replaceChildren(...spec.lamps.map((lamp) => rowOf(spec, lamp)));
  };
  const paint = (): void => {
    const [low, high] = [Math.min(spec.brush.from, spec.brush.to), Math.max(spec.brush.from, spec.brush.to)];
    spec.lamps.forEach((lamp, index) => {
      const row = node.children[index];
      if (row === undefined) return;
      const mine = spec.brush.device === lamp.id;
      row.classList.toggle("on", mine);
      row.querySelector(".dreamview-lamp-name")?.setAttribute("aria-pressed", String(mine));
      Array.from(row.querySelector(".dreamview-zones")?.children ?? []).forEach((box, zone) => {
        box.classList.toggle("picked", mine && zone >= low && zone <= high);
      });
    });
  };
  const mark = (device: string | null, from = 0, to = -1): void => {
    spec.lamps.forEach((lamp, index) => {
      const boxes = node.children[index]?.querySelector(".dreamview-zones")?.children ?? [];
      Array.from(boxes).forEach((box, zone) => {
        box.classList.toggle("marked", lamp.id === device && zone >= from && zone <= to);
      });
    });
  };
  update();
  return { node, update, paint, mark };
}
