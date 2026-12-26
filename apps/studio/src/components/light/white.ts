import { clamp } from "../../core/math.ts";

export type Rgb = [number, number, number];

const WARM: Rgb = [255, 180, 107];
const NEUTRAL: Rgb = [255, 244, 229];
const COLD: Rgb = [205, 220, 255];

function mix(from: Rgb, to: Rgb, ratio: number): Rgb {
  const r = clamp(ratio, [0, 1]);
  const at = (index: 0 | 1 | 2): number => Math.round(from[index] + (to[index] - from[index]) * r);
  return [at(0), at(1), at(2)];
}

/** The color of a white temperature, for a swatch. The steps are approximate. The Stream Deck plugin bundles it. */
export const whiteRgb = (kelvin: number): Rgb =>
  kelvin <= 6500 ? mix(WARM, NEUTRAL, (kelvin - 2000) / 4500) : mix(NEUTRAL, COLD, (kelvin - 6500) / 2500);

export const white = (kelvin: number): string => `rgb(${whiteRgb(kelvin).join(" ")})`;
