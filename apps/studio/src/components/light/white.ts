import { clamp } from "../../core/math.ts";

const WARM = [255, 180, 107];
const NEUTRAL = [255, 244, 229];
const COLD = [205, 220, 255];

function mix(from: number[], to: number[], ratio: number): number[] {
  const r = clamp(ratio, [0, 1]);
  return from.map((value, index) => Math.round(value + ((to[index] ?? value) - value) * r));
}

/** The color of a white temperature, for a swatch. The steps are approximate. */
export function white(kelvin: number): string {
  const rgb = kelvin <= 6500 ? mix(WARM, NEUTRAL, (kelvin - 2000) / 4500) : mix(NEUTRAL, COLD, (kelvin - 6500) / 2500);
  return `rgb(${rgb.join(" ")})`;
}
