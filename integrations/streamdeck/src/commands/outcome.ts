import { type Json, objects, text } from "../studio/json.ts";
import type { Studio } from "../studio/studio.ts";

/** The answer of a change: a light that fails stops no other one. Throws when every light failed. */
export function check(answer: Json): void {
  const devices = objects(answer["devices"]);
  if (devices.length > 0 && devices.every((device) => device["ok"] !== true)) throw new Error("no light took the change");
}

/** For a change that the keys show before its answer: a failure puts the real state back. */
export async function settle(studio: Studio, sent: Promise<Json>): Promise<void> {
  try {
    const answer = await sent;
    for (const device of objects(answer["devices"])) {
      if (device["ok"] !== true) studio.lights.delete(text(device["id"]) ?? "");
    }
    studio.changed();
    check(answer);
  } catch (error) {
    // The key shows its alert now, and not after the read.
    studio.readLights(false).catch(() => null);
    throw error;
  }
}
