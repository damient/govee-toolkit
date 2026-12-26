import { clamp } from "../../../../apps/studio/src/core/math.ts";
import type { Json } from "../studio/json.ts";
import type { Studio } from "../studio/studio.ts";
import { awake } from "./lights.ts";
import { applyMoves } from "./outcome.ts";

const WHITE = "#ffffff";

export type Look = { color: string } | { kelvin: number };

/** An empty `room` is the home. A light that takes the look also turns on. Throws when none takes it. */
export async function show(studio: Studio, room: string, look: Look): Promise<void> {
  const lights = await awake(studio, room);
  const moves = lights.flatMap((light): { light: typeof light; change: Json }[] => {
    if ("color" in look) return light.color ? [{ light, change: { color: look.color } }] : [];
    if (light.white === null) return light.color ? [{ light, change: { color: WHITE } }] : [];
    return [{ light, change: { color_temp: clamp(look.kelvin, light.white) } }];
  });
  if (moves.length === 0) throw new Error("no light takes this look");
  for (const { light } of moves) light.on = true;
  studio.changed();
  await applyMoves(studio, moves, { power: true, transition: true });
}
