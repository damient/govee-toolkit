import { stop } from "../commands/player.ts";
import type { Studio } from "../studio/studio.ts";
import { type Look, StudioKey } from "./base.ts";

export class StopKey extends StudioKey {
  constructor(studio: Studio) {
    super("stop", studio);
  }

  look(): Look {
    return {};
  }

  press(): Promise<void> {
    return stop(this.studio);
  }
}
