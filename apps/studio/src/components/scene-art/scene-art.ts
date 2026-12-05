import "./scene-art.css";
import type { BasicScene, LightState } from "../../core/basic-scenes.ts";
import { element } from "../../core/dom.ts";
import { white } from "../light/white.ts";

/** The most colors that a picture shows. */
const MOST = 6;

/** The colors that `light` shows, each with its share of the light. */
function colorsOf(light: LightState): [string, number][] {
  if (light.on !== true) return [];
  const cells = light.drawing;
  if (cells !== undefined) return cells.map((color) => [color.toLowerCase(), 1 / cells.length]);
  if (light.kelvin !== undefined) return [[white(light.kelvin), 1]];
  return light.color === undefined ? [] : [[light.color.toLowerCase(), 1]];
}

/** The colors of `scene` that weigh the most, black out. The brightness of a light does not change its color. */
function palette(scene: BasicScene): string[] {
  const weight = new Map<string, number>();
  for (const light of scene.lights) {
    for (const [color, share] of colorsOf(light)) {
      if (color === "#000000") continue;
      weight.set(color, (weight.get(color) ?? 0) + share);
    }
  }
  // A color takes the place of the lightest one it outweighs.
  const kept: [string, number][] = [];
  for (const entry of weight) {
    const at = kept.findIndex((other) => other[1] < entry[1]);
    kept.splice(at === -1 ? kept.length : at, 0, entry);
  }
  return kept.slice(0, MOST).map(([color]) => color);
}

/** A generator of numbers in [0, 1) that `seed` fixes: one scene always gets one picture. */
function random(seed: string): () => number {
  let state = 2_166_136_261;
  for (let at = 0; at < seed.length; at += 1) state = Math.imul(state ^ (seed.codePointAt(at) ?? 0), 16_777_619);
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let value = Math.imul(state ^ (state >>> 15), 1 | state);
    value ^= value + Math.imul(value ^ (value >>> 7), 61 | value);
    return ((value ^ (value >>> 14)) >>> 0) / 4_294_967_296;
  };
}

/** Blurred spots of `colors`, the heaviest first. `seed` fixes their places. */
function blobArt(colors: string[], seed: string): HTMLElement {
  const art = element("span", "scene-art");
  art.setAttribute("aria-hidden", "true");
  if (colors.length === 0) {
    art.classList.add("off");
    return art;
  }
  const next = random(seed);
  // The picture shows the middle of the spots: `inset` in scene-art.css.
  const spots = colors.map((color, index) => {
    const x = Math.round(20 + next() * 60);
    const y = Math.round(20 + next() * 60);
    // The first colors weigh the most, so they get the largest spots.
    const size = Math.round(55 - index * 4 + next() * 15);
    return `radial-gradient(circle at ${String(x)}% ${String(y)}%, ${color} 0, transparent ${String(size)}%)`;
  });
  const blobs = element("span", "scene-art-blobs");
  blobs.style.background = [...spots, colors[0] ?? "black"].join(", ");
  art.append(blobs);
  return art;
}

/** Blurred spots of the colors of `scene`. A scene with every light off gives a dark picture. */
export function sceneArt(scene: BasicScene): HTMLElement {
  return blobArt(palette(scene), scene.id + scene.name);
}

/** Spots of 4 neighbor hues that `seed` picks: one track always gets one picture. */
export function seededArt(seed: string): HTMLElement {
  const next = random(seed);
  const hue = Math.round(next() * 360);
  const colors = [0, 1, 2, 3].map((index) => {
    const shift = Math.round((next() - 0.5) * 90);
    const saturation = Math.round(65 + next() * 20);
    const lightness = Math.round(48 + next() * 14);
    return `hsl(${String((hue + shift + index * 12) % 360)} ${String(saturation)}% ${String(lightness)}%)`;
  });
  return blobArt(colors, seed);
}
