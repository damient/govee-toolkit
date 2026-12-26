import type { Light } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { settle } from "./outcome.ts";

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

/** Dims every light that is on. Presses that come during a send add up in the next one. The keys show the new level before the lights take it. */
export class Dimmer {
  readonly #studio: Studio;
  #steps = 0;
  #size = 10;
  #sending: Promise<void> | null = null;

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
    if (this.#studio.lights.size === 0) await this.#studio.readLights(false);
    while (this.#steps !== 0) {
      const steps = this.#steps;
      this.#steps = 0;
      // Each send starts from the levels of the last one.
      // oxlint-disable-next-line no-await-in-loop
      await this.#send(steps);
    }
  }

  async #send(steps: number): Promise<void> {
    const lights = lit(this.#studio);
    if (lights.length === 0) throw new Error("no light is on");
    const moves = lights
      .map((light) => ({ light, level: nextLevel(light.brightness, steps, this.#size, light.range) }))
      .filter(({ light, level }) => light.brightness !== level);
    for (const { light, level } of moves) light.brightness = level;
    this.#studio.changed();
    const groups = Map.groupBy(moves, ({ level }) => level);
    await Promise.all(
      [...groups].map(([level, members]) =>
        settle(this.#studio, this.#studio.request("POST", "/apply", { ids: members.map(({ light }) => light.id), brightness: level })),
      ),
    );
  }
}
