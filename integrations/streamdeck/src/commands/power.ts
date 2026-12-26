import type { Studio } from "../studio/studio.ts";
import { check } from "./outcome.ts";

export type Power = "toggle" | "on" | "off";

/** Answers at the first light that is on: a light that does not answer holds nobody. */
async function anyOn(studio: Studio): Promise<boolean> {
  const reachable = await studio.lightIds(true);
  const ids = reachable.length > 0 ? reachable : await studio.lightIds();
  const lit = ids.map(async (id) => {
    if ((await studio.readLight(id)).on !== true) throw new Error("off");
  });
  return Promise.any(lit).then(
    () => true,
    () => false,
  );
}

/** Every light of the home. A toggle turns them all off when one is on. */
export async function power(studio: Studio, wanted: Power): Promise<void> {
  const on = wanted === "toggle" ? !(await anyOn(studio)) : wanted === "on";
  const ids = await studio.lightIds();
  if (ids.length === 0) throw new Error("Studio has no light");
  check(await studio.request("POST", "/apply", { ids, power: on, transition: true }));
}

export const isLit = (studio: Studio): boolean => [...studio.lights.values()].some((light) => light.on === true);
