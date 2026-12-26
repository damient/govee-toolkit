import { type Json, isObject, objects, text } from "../studio/json.ts";
import type { Light } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";

export function check(answer: Json): void {
  const devices = objects(answer["devices"]);
  if (devices.length > 0 && devices.every((device) => device["ok"] !== true)) throw new Error("no light took the change");
}

/** A light that does not answer stays out until a read. A light that refused is there: its real state comes back. */
function put(studio: Studio, device: Json): void {
  const light = studio.lights.get(text(device["id"]) ?? "");
  if (device["ok"] === true || light === undefined) return;
  if (isObject(device["error"]) && device["error"]["offline"] === true) light.on = null;
  else studio.readLight(light.id).catch(() => null);
}

/** For a change that the keys show before its answer: a failure puts the real state back. */
export async function settle(studio: Studio, sent: Promise<Json>): Promise<void> {
  try {
    const answer = await sent;
    for (const device of objects(answer["devices"])) put(studio, device);
    studio.changed();
    check(answer);
  } catch (error) {
    // The key shows its alert now, and not after the read.
    studio.readLights().catch(() => null);
    throw error;
  }
}

export async function applyMoves(studio: Studio, moves: { light: Light; change: Json }[], common: Json = {}): Promise<void> {
  const groups = Map.groupBy(moves, ({ change }) => JSON.stringify(change));
  await Promise.all(
    [...groups.values()].map((members) => {
      const ids = members.map(({ light }) => light.id);
      return settle(studio, studio.apply({ ids, ...common, ...members[0]?.change }));
    }),
  );
}
