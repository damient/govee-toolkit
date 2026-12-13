// An empty `lights` in the settings takes every light.

import type { Light } from "../../core/dreamview.ts";
import { changed, model } from "./model.ts";

/** The others show their reason and no box. */
export const pickable = (light: Light): boolean => light.state !== "no_lan" && light.state !== "no_color";

export function chosen(id: string): boolean {
  const lights = model().lights;
  return lights.length === 0 || lights.includes(id);
}

/** Every light chosen saves an empty list, so a new light joins. The last chosen light stays: answers `false`. */
export function choose(id: string, on: boolean, all: string[]): boolean {
  const next = new Set(all.filter((item) => chosen(item)));
  if (on) next.add(id);
  else next.delete(id);
  if (next.size === 0) return false;
  model().lights = all.every((item) => next.has(item)) ? [] : all.filter((item) => next.has(item));
  changed();
  return true;
}
