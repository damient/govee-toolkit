import type { Light } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { check } from "./outcome.ts";

/** A level read less than this long ago stays good for the next press. */
const FRESH_MS = 5000;

/** The next multiple of `step`, in the bounds of the light. `steps` is negative to dim. */
export function nextLevel(level: number, steps: number, step: number, [min, max]: readonly [number, number]): number {
  const at = steps > 0 ? Math.floor(level / step) : Math.ceil(level / step);
  return Math.min(max, Math.max(min, (at + steps) * step));
}

type Lit = Light & { brightness: number; range: readonly [number, number] };

const lit = (studio: Studio): Lit[] =>
  [...studio.lights.values()].filter((light): light is Lit => light.on === true && light.brightness !== null && light.range !== null);

/** The mean level of the lights that are on, or `null` when none is. */
export function meanLevel(studio: Studio): number | null {
  const lights = lit(studio);
  return lights.length === 0 ? null : Math.round(lights.reduce((sum, light) => sum + light.brightness, 0) / lights.length);
}

/** Dims every light that is on. Presses that come during a send add up in the next one. */
export class Dimmer {
  readonly #studio: Studio;
  #steps = 0;
  #size = 10;
  #sending: Promise<void> | null = null;
  #read = 0;

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  /** Throws when no light is on, or when no light took the change. */
  press(steps: number, size: number): Promise<void> {
    this.#steps += steps;
    this.#size = size;
    this.#sending ??= this.#drain().finally(() => {
      this.#sending = null;
      this.#steps = 0;
    });
    return this.#sending;
  }

  async #drain(): Promise<void> {
    if (Date.now() - this.#read > FRESH_MS) await this.#studio.readLights();
    while (this.#steps !== 0) {
      const steps = this.#steps;
      this.#steps = 0;
      // Each send starts from the levels of the last one.
      // oxlint-disable-next-line no-await-in-loop
      await this.#send(steps);
      this.#read = Date.now();
    }
  }

  async #send(steps: number): Promise<void> {
    const lights = lit(this.#studio);
    if (lights.length === 0) throw new Error("no light is on");
    const levels = Map.groupBy(lights, (light) => nextLevel(light.brightness, steps, this.#size, light.range));
    await Promise.all(
      [...levels].map(async ([level, members]) => {
        const ids = members.filter((light) => light.brightness !== level).map((light) => light.id);
        if (ids.length === 0) return;
        check(await this.#studio.request("POST", "/apply", { ids, brightness: level }));
        for (const light of members) light.brightness = level;
      }),
    );
  }
}
