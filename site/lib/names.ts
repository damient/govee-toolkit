// A model name ends with its size. The models of one name in other sizes are one product.

const LENGTH = /\s*\((?:(\d+(?:\.\d+)?)\*)?(\d+(?:\.\d+)?)m\)$/u;
// A shape can follow the centimeters: "(38cm, round)".
const CENTIMETERS = /\s*\((\d+(?:\.\d+)?)cm(?:, (round|square))?\)$/u;
const LEDS = /\s*\((\d+) LED\)$/u;
const PACK = /\s*\((\d+) Pack\)$/u;

/** The name without its size, as written. */
export const stem = (name: string): string =>
  name.replace(LENGTH, "").replace(CENTIMETERS, "").replace(LEDS, "").replace(PACK, "").trim();

const keys = new Map<string, string>();

/** The key that groups the models of one name, cached: each model page compares every name. */
export function bare(name: string): string {
  let key = keys.get(name);
  if (key === undefined) {
    key = stem(name).toLowerCase();
    keys.set(name, key);
  }
  return key;
}

/** The size as the name writes it. Empty where the name gives none. */
export function sizeText(name: string): string {
  const m = LENGTH.exec(name);
  if (m !== null) return `${m[1] === undefined ? "" : `${m[1]}*`}${m[2]}m`;
  const cm = CENTIMETERS.exec(name);
  if (cm !== null) return `${cm[1]}cm`;
  const leds = LEDS.exec(name);
  if (leds !== null) return `${leds[1]} LED`;
  const pack = PACK.exec(name);
  return pack === null ? "" : `${pack[1]} Pack`;
}

/** The shape that the name gives after its centimeters. Empty where it gives none. */
export const shapeText = (name: string): string => CENTIMETERS.exec(name)?.[2] ?? "";

/** The sort rank of the size: the length in meters, else the LED count or the pack count, else 0. */
export function size(name: string): number {
  const m = LENGTH.exec(name);
  if (m !== null) return Number(m[1] ?? 1) * Number(m[2]);
  const cm = CENTIMETERS.exec(name);
  if (cm !== null) return Number(cm[1]) / 100;
  return Number(LEDS.exec(name)?.[1] ?? PACK.exec(name)?.[1] ?? 0);
}

/** Sorts the models of one name from the smallest size to the largest, then by SKU. */
export const bySize = (a: { sku: string; name: string }, b: { sku: string; name: string }): number =>
  size(a.name) - size(b.name) || a.sku.localeCompare(b.sku);
