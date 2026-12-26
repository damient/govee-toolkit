import type { Json } from "../studio/json.ts";
import type { Studio } from "../studio/studio.ts";
import { awake } from "./lights.ts";
import { settle } from "./outcome.ts";

/** A color as `#rrggbb`, or a white temperature in kelvin. */
export type Look = { color: string } | { kelvin: number };

/**
 * Turns on every light of the room that takes the look, and gives it the look. An empty `room` is the home.
 * A light takes the white of its own range that is nearest.
 */
export async function show(studio: Studio, room: string, look: Look): Promise<void> {
  const lights = await awake(studio, room);
  const moves = lights.flatMap((light): { light: typeof light; change: Json }[] => {
    if ("color" in look) return light.color ? [{ light, change: { color: look.color } }] : [];
    if (light.white === null) return [];
    const [min, max] = light.white;
    return [{ light, change: { color_temp: Math.min(max, Math.max(min, look.kelvin)) } }];
  });
  if (moves.length === 0) throw new Error("no light takes this look");
  for (const { light } of moves) light.on = true;
  studio.changed();
  const groups = Map.groupBy(moves, ({ change }) => JSON.stringify(change));
  await Promise.all(
    [...groups.values()].map((members) => {
      const ids = members.map(({ light }) => light.id);
      return settle(studio, studio.request("POST", "/apply", { ids, power: true, ...members[0]?.change, transition: true }));
    }),
  );
}
