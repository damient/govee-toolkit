import { clamp } from "../../../../apps/studio/src/core/math.ts";
import type { Light } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { applyMoves } from "./outcome.ts";

/** The next multiple of `step`. `steps` is negative to dim. */
export function nextLevel(level: number, steps: number, step: number, range: readonly [number, number]): number {
  const at = steps > 0 ? Math.floor(level / step) : Math.ceil(level / step);
  return clamp((at + steps) * step, range);
}

type Lit = Light & { brightness: number; range: readonly [number, number] };

const lit = (studio: Studio): Lit[] =>
  [...studio.lights.values()].filter((light): light is Lit => light.on === true && light.brightness !== null && light.range !== null);

export function meanLevel(studio: Studio): number | null {
  const lights = lit(studio);
  return lights.length === 0 ? null : Math.round(lights.reduce((sum, light) => sum + light.brightness, 0) / lights.length);
}

/** Presses that come during a send add up in the next one. */
export class Dimmer {
  readonly #studio: Studio;
  #steps = 0;
  #size = 10;
  #sending: Promise<void> | null = null;

  constructor(studio: Studio) {
    this.#studio = studio;
  }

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
    if (this.#studio.lights.size === 0) await this.#studio.readLights();
    while (this.#steps !== 0) {
      const steps = this.#steps;
      this.#steps = 0;
      // oxlint-disable-next-line no-await-in-loop -- each send starts from the levels of the last one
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
    await applyMoves(
      this.#studio,
      moves.map(({ light, level }) => ({ light, change: { brightness: level } })),
    );
  }
}
