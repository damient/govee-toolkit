import { type Json, objects } from "../studio/json.ts";

/** The answer of a change: a light that fails stops no other one. Throws when every light failed. */
export function check(answer: Json): void {
  const devices = objects(answer["devices"]);
  if (devices.length > 0 && devices.every((device) => device["ok"] !== true)) throw new Error("no light took the change");
}
