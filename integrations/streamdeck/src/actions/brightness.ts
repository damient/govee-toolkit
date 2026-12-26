import { type Dimmer, meanLevel } from "../commands/brightness.ts";
import type { Studio } from "../studio/studio.ts";
import { type Look, StudioKey } from "./base.ts";

const STEP = 10;

export class BrightnessKey extends StudioKey<{ step: string }> {
  readonly #dimmer: Dimmer;
  readonly #way: 1 | -1;
  /** Leaves the bottom of the key to the level. */
  readonly #image: string;

  constructor(studio: Studio, dimmer: Dimmer, way: 1 | -1) {
    const id = way === 1 ? "brightness-up" : "brightness-down";
    super(id, studio);
    this.#image = `imgs/actions/${id}-level.svg`;
    this.#dimmer = dimmer;
    this.#way = way;
  }

  look(): Look {
    const level = meanLevel(this.studio);
    return level === null ? { image: null, title: "" } : { image: this.#image, title: `${String(level)}%` };
  }

  press(settings: { step?: string }): Promise<void> {
    const step = Number(settings.step);
    return this.#dimmer.press(this.#way, step >= 1 && step <= 50 ? step : STEP);
  }
}
