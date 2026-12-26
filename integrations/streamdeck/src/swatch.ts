import { readFileSync } from "node:fs";
import { join } from "node:path";

type Rgb = [number, number, number];

/** How a white looks on a screen, by temperature in kelvin. */
const WHITES: readonly (readonly [number, Rgb])[] = [
  [2000, [255, 147, 41]],
  [2700, [255, 180, 107]],
  [4000, [255, 217, 176]],
  [6500, [255, 249, 253]],
  [9000, [214, 228, 255]],
];

function mix(from: Rgb, to: Rgb, part: number): Rgb {
  const at = (i: 0 | 1 | 2): number => Math.round(from[i] + (to[i] - from[i]) * part);
  return [at(0), at(1), at(2)];
}

const hex = (rgb: Rgb): string => `#${rgb.map((value) => value.toString(16).padStart(2, "0")).join("")}`;

export function whiteOf(kelvin: number): Rgb {
  const next = WHITES.findIndex(([at]) => at >= kelvin);
  const high = WHITES.at(next);
  const low = WHITES[next - 1];
  if (high === undefined) return [255, 255, 255];
  // Below the first one, or above the last one.
  if (low === undefined || next === -1) return high[1];
  return mix(low[1], high[1], (kelvin - low[0]) / (high[0] - low[0]));
}

/** The images of the keys that show a color. */
export class Swatch {
  readonly #folder: string;
  readonly #templates = new Map<string, string>();

  /** `folder` holds the templates, which `build.ts` writes. */
  constructor(folder: string) {
    this.#folder = folder;
  }

  /** `color` is `#rrggbb`. `titled` leaves the bottom of the key to a title. */
  color(color: string, titled: boolean): string {
    const at = (from: number): number => Number.parseInt(color.slice(from, from + 2), 16);
    return this.#image(titled ? "color-template-room" : "color-template", [at(1), at(3), at(5)]);
  }

  white(kelvin: number, titled: boolean): string {
    return this.#image(titled ? "white-template-room" : "white-template", whiteOf(kelvin));
  }

  #image(name: string, rgb: Rgb): string {
    const template = this.#templates.get(name) ?? readFileSync(join(this.#folder, `${name}.svg`), "utf8");
    this.#templates.set(name, template);
    const [red, green, blue] = rgb;
    const light = 0.299 * red + 0.587 * green + 0.114 * blue > 150;
    // The title is white: the bottom of the key stays dark.
    const svg = template
      .replaceAll("FROM", hex(rgb))
      .replaceAll("TO", hex(mix(rgb, [10, 13, 20], 0.75)))
      .replaceAll("MARK", light ? "#16151a" : "#ffffff");
    return `data:image/svg+xml,${encodeURIComponent(svg)}`;
  }
}
