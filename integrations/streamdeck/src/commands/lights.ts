import type { Light } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";

function lightsOf(studio: Studio, room: string): Light[] {
  const lights = [...studio.lights.values()];
  if (room === "") return lights;
  const found = studio.rooms.find((item) => item.id === room);
  if (found === undefined) throw new Error("the room is gone");
  return lights.filter((light) => found.devices.includes(light.id));
}

/** A light that does not answer costs a scan of 2 s: a command leaves it out. */
export const answering = (studio: Studio, room: string): Light[] => lightsOf(studio, room).filter((light) => light.on !== null);

/** Reads the lights again when none answers. Throws when none does after it. */
export async function awake(studio: Studio, room: string): Promise<Light[]> {
  if (answering(studio, room).length === 0) await studio.readLights();
  const lights = answering(studio, room);
  if (lights.length === 0) throw new Error("no light answers");
  return lights;
}

export function isLit(studio: Studio, room = ""): boolean {
  // `answering` throws for a room that is gone.
  if (room !== "" && !studio.rooms.some((item) => item.id === room)) return false;
  return answering(studio, room).some((light) => light.on === true);
}
