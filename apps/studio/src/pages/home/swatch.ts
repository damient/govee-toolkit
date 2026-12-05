import { keptScenes, sceneIcon } from "../../core/light-scenes.ts";

/** One hard band per LED, in LED order. Neighbors of one color share a band. */
export function bands(colors: string[]): string {
  const step = 100 / colors.length;
  const stops: string[] = [];
  let from = 0;
  colors.forEach((color, cell) => {
    if (colors[cell + 1] === color) return;
    const to = (cell + 1) * step;
    stops.push(`${color} ${from.toFixed(2)}% ${to.toFixed(2)}%`);
    from = to;
  });
  return `linear-gradient(90deg, ${stops.join(", ")})`;
}

/** The side of the canvas that reads an icon. */
const SIDE = 24;
/** A hue takes a stop when it covers this part of the colored pixels at least. */
const SHARE = 0.06;
const STOPS = 4;

interface Bin {
  count: number;
  r: number;
  g: number;
  b: number;
  x: number;
}

/** The bin of the hue of a vivid pixel, or `null` for a gray, a dark or a pale pixel. */
function hueBin(r: number, g: number, b: number): number | null {
  const high = Math.max(r, g, b);
  const low = Math.min(r, g, b);
  if (high < 70 || high - low < 60 || low > 220) return null;
  const span = high - low;
  let hue = 0;
  if (high === r) hue = ((g - b) / span + 6) % 6;
  else if (high === g) hue = (b - r) / span + 2;
  else hue = (r - g) / span + 4;
  return Math.floor(hue * 2) % 12;
}

function binsOf(data: Uint8ClampedArray): Bin[] {
  const bins: Bin[] = Array.from({ length: 12 }, () => ({
    count: 0,
    r: 0,
    g: 0,
    b: 0,
    x: 0,
  }));
  for (let at = 0; at < data.length; at += 4) {
    const [r = 0, g = 0, b = 0, a = 0] = data.subarray(at, at + 4);
    const bin = a < 200 ? null : hueBin(r, g, b);
    const into = bin === null ? undefined : bins[bin];
    if (into === undefined) continue;
    Object.assign(into, {
      count: into.count + 1,
      r: into.r + r,
      g: into.g + g,
      b: into.b + b,
      x: into.x + ((at / 4) % SIDE),
    });
  }
  return bins;
}

const hex = (value: number): string =>
  Math.round(value).toString(16).padStart(2, "0");

/** A gradient of the vivid colors of the image at `url`, left to right as the image places them. `null` when it has none or does not load. */
function gradientOf(url: string): Promise<string | null> {
  return new Promise((resolve) => {
    const image = new Image();
    image.addEventListener("error", () => {
      resolve(null);
    });
    image.addEventListener("load", () => {
      const canvas = document.createElement("canvas");
      canvas.width = SIDE;
      canvas.height = SIDE;
      const context = canvas.getContext("2d", { willReadFrequently: true });
      if (context === null) {
        resolve(null);
        return;
      }
      context.drawImage(image, 0, 0, SIDE, SIDE);
      const bins = binsOf(context.getImageData(0, 0, SIDE, SIDE).data);
      const total = bins.reduce((sum, bin) => sum + bin.count, 0);
      const vivid = bins.filter(
        (bin) => bin.count > 0 && bin.count >= total * SHARE,
      );
      vivid.sort((a, b) => b.count - a.count);
      const top = vivid.slice(0, STOPS);
      top.sort((a, b) => a.x / a.count - b.x / b.count);
      const kept = top.map(
        (bin) =>
          `#${hex(bin.r / bin.count)}${hex(bin.g / bin.count)}${hex(bin.b / bin.count)}`,
      );
      if (kept.length === 0) resolve(null);
      else
        resolve(
          kept.length === 1
            ? (kept[0] ?? null)
            : `linear-gradient(90deg, ${kept.join(", ")})`,
        );
    });
    image.src = url;
  });
}

const gradients = new Map<string, Promise<string | null>>();

/** `gradientOf`, read once for each icon. A load that fails is tried again on the next call. */
function iconGradient(url: string): Promise<string | null> {
  const known = gradients.get(url);
  if (known !== undefined) return known;
  const made = gradientOf(url).then((paint) => {
    if (paint === null) gradients.delete(url);
    return paint;
  });
  gradients.set(url, made);
  return made;
}

/**
 * Gives `paint` the colors of `scene` on the light `id`: the colors of its choice `hue` when the kept list of scenes
 * holds them, else the colors of its icon once they load. A failed load gives nothing.
 */
export function scenePaint(id: string, scene: string, hue: number, paint: (value: string) => void): void {
  const tone = keptScenes(id)
    ?.find((item) => String(item.code) === scene)
    ?.tones.find((item) => item.hue === hue);
  const [first, ...rest] = tone?.colors ?? [];
  if (first !== undefined) {
    paint(rest.length === 0 ? first : `linear-gradient(90deg, ${[first, ...rest].join(", ")})`);
    return;
  }
  const url = sceneIcon(id, scene);
  if (url === null) return;
  void iconGradient(url).then((value) => {
    if (value !== null) paint(value);
  });
}
