import { findScene, playScene } from "../commands/scene.ts";
import { shows } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { wrap } from "../title.ts";
import { type Look, StudioKey } from "./base.ts";

const image = (kind: string, active: boolean): string => `imgs/actions/scene-${kind}${active ? "-active" : ""}.svg`;

/** `name` is the last name of the scene, for the title before Studio answers. */
interface SceneSettings extends Record<string, string> {
  scene: string;
  name: string;
}

export class SceneKey extends StudioKey<SceneSettings> {
  /** A second press would pause what the first one loads. */
  readonly #pressing = new Set<string>();

  constructor(studio: Studio) {
    super("scene", studio);
  }

  look(settings: Partial<SceneSettings>): Look {
    const { scene: key = "", name = "" } = settings;
    const scene = findScene(this.studio, key);
    const active = scene !== undefined && shows(scene, this.studio.active, this.studio.players);
    const title = wrap(scene?.name ?? name);
    // Before Studio answers, a chosen scene has its name alone.
    return { image: title === "" ? null : image(scene?.kind ?? "stage", active), title };
  }

  async press(settings: Partial<SceneSettings>): Promise<void> {
    const { scene: key = "" } = settings;
    if (this.#pressing.has(key)) return;
    this.#pressing.add(key);
    try {
      await playScene(this.studio, key);
    } finally {
      this.#pressing.delete(key);
    }
  }
}
