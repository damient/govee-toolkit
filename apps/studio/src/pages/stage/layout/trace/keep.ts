// The light in the layout: which lights a photo can trace, and how a traced shape becomes the path of one.

import type { Vec3 } from "../../../../core/stage.ts";
import { CATEGORIES, SHAPES, changed, checkpoint, device, light, round, state } from "../model.ts";

/** A strip or a neon rope: one light along a cable, not a chain of separate lights. */
export function traceable(id: string): boolean {
  const d = device(id);
  if (!d || d.chain) return false;
  return (SHAPES[d.family ?? ""] ?? CATEGORIES[d.category ?? ""]) === "strip";
}

/** A neon rope: its LEDs sit at one pitch along the cable, so the shape alone places them, with no white dots. */
export function linear(id: string): boolean {
  const d = device(id);
  return d?.family === "rgbic-neon-rope" || d?.category === "Neon Rope Light";
}

/** Writes the shape to the light as a free path, as one step of the undo history. `along` gives the place of each joint along the light. */
export function keep(id: string, path: Vec3[], along: number[]): void {
  if (path.length < 2) return;
  checkpoint();
  // A light that the user starts to place has no placement yet.
  const l = light(id) ?? { device: id };
  if (!state.lights.includes(l)) state.lights.push(l);
  l.path = path.map((p): Vec3 => [round(p[0]), round(p[1]), round(Math.max(0, p[2]))]);
  l.free = true;
  l.along = along;
  delete l.position;
  delete l.up;
  delete l.facing;
  delete l.facings;
  changed();
}

