import type { Light } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { answering, awake, isLit } from "./lights.ts";
import { settle } from "./outcome.ts";

export type Power = "toggle" | "on" | "off";

/** The keys show the new state before the lights take it. */
export class Switch {
  readonly #studio: Studio;
  readonly #room: string;
  #next: boolean | null = null;
  #sending: Promise<void> | null = null;

  constructor(studio: Studio, room = "") {
    this.#studio = studio;
    this.#room = room;
  }

  async press(wanted: Power): Promise<void> {
    // No wait when a light answers: the key shows its new state at once.
    if (answering(this.#studio, this.#room).length === 0) await awake(this.#studio, this.#room);
    this.#next = wanted === "toggle" ? !isLit(this.#studio, this.#room) : wanted === "on";
    this.#show(this.#next);
    this.#sending ??= this.#drain().finally(() => {
      this.#sending = null;
      this.#next = null;
    });
    await this.#sending;
  }

  #show(on: boolean): Light[] {
    const lights = answering(this.#studio, this.#room);
    for (const light of lights) light.on = on;
    this.#studio.changed();
    return lights;
  }

  async #drain(): Promise<void> {
    while (this.#next !== null) {
      const on = this.#next;
      this.#next = null;
      const ids = this.#show(on).map((light) => light.id);
      // oxlint-disable-next-line no-await-in-loop -- the last press wins
      await settle(this.#studio, this.#studio.request("POST", "/apply", { ids, power: on, transition: true }));
    }
  }
}
