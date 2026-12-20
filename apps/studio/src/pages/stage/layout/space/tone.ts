// The colors and the materials of the 3D view. The lit view keeps each surface a step above black, and the light of the pixels adds to it.

import * as THREE from "three";
import { state } from "../model.ts";

const probe = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });

/** The colors that the canvas read, by CSS text. A read costs a readback of the canvas. */
const read = new Map<string, THREE.Color>();

/** Any CSS color, as the canvas reads it. A token of the theme can be `color(srgb ...)` or `oklab(...)`, which `THREE.Color` does not read. */
export function color(css: string): THREE.Color {
  const known = read.get(css);
  if (known) return known.clone();
  if (!probe) return new THREE.Color(0x808080);
  probe.clearRect(0, 0, 1, 1);
  probe.fillStyle = css;
  probe.fillRect(0, 0, 1, 1);
  const [r = 0, g = 0, b = 0] = probe.getImageData(0, 0, 1, 1).data;
  const out = new THREE.Color().setRGB(r / 255, g / 255, b / 255, THREE.SRGBColorSpace);
  read.set(css, out);
  return out.clone();
}

/** The surfaces of the room in the lit view. */
export const ROOM = { floor: "rgb(34, 37, 46)", wallA: "rgb(40, 43, 54)", wallB: "rgb(46, 49, 62)" };
/** The share of its own color that an object shows in the dark, in the lit view. */
const DIM = 0.32;
/** The share of the light that a surface reflects, in the lit view. */
const ALBEDO = 0.85;

/** A surface in `css`. In the lit view, `dark` is its color without light: the room gives it, an object takes a share of its own color. */
export function surface(css: string, dark?: string, side: THREE.Side = THREE.FrontSide): THREE.MeshStandardMaterial {
  if (!state.lit) return new THREE.MeshStandardMaterial({ color: color(css), roughness: 0.85, side });
  const own = color(css);
  return new THREE.MeshStandardMaterial({
    color: dark === undefined ? own.clone().multiplyScalar(ALBEDO) : new THREE.Color(ALBEDO, ALBEDO, ALBEDO),
    emissive: dark === undefined ? own.multiplyScalar(DIM) : color(dark),
    roughness: 0.9,
    side,
  });
}

/** A surface that glows in the color of a light. */
export function glowing(hue: number, alpha = 1): THREE.MeshStandardMaterial {
  const c = new THREE.Color().setHSL(hue / 360, 0.9, 0.62, THREE.SRGBColorSpace);
  return new THREE.MeshStandardMaterial({ color: c, emissive: c, emissiveIntensity: 0.6, transparent: alpha < 1, opacity: alpha });
}

/** Makes `m` see-through, for a block or a light that is not placed yet. */
export function ghost(m: { transparent: boolean; opacity: number; depthWrite: boolean }): void {
  m.transparent = true;
  m.opacity = 0.45;
  m.depthWrite = false;
}
