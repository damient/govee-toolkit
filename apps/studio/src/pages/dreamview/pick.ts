// The lights that a start takes: `lights` of the settings, where an empty list takes every light.

import type { Light } from "../../core/dreamview.ts";
import { changed, model } from "./model.ts";

/** A light that DreamView can send colors to. The others show their reason and no box. */
export const pickable = (light: Light): boolean => light.state !== "no_lan" && light.state !== "no_color";

export function chosen(id: string): boolean {
  const lights = model().lights;
  return lights.length === 0 || lights.includes(id);
}

/**
 * Add `id` to the lights of a start, or take it out. `all` gives the device IDs of the lights that a box shows. Every
 * light chosen saves an empty list, so a new light joins. The last chosen light stays: answers `false` and saves nothing.
 */
export function choose(id: string, on: boolean, all: string[]): boolean {
  const next = new Set(all.filter((item) => chosen(item)));
  if (on) next.add(id);
  else next.delete(id);
  if (next.size === 0) return false;
  model().lights = all.every((item) => next.has(item)) ? [] : all.filter((item) => next.has(item));
  changed();
  return true;
}
