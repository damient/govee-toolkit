import { isPlaying, playPause } from "../commands/player.ts";
import type { Studio } from "../studio/studio.ts";
import { type Look, StudioKey } from "./base.ts";

export class PlayPauseKey extends StudioKey {
  constructor(studio: Studio) {
    super("play-pause", studio);
  }

  look(): Look {
    return { state: isPlaying(this.studio) ? 1 : 0 };
  }

  press(_settings: object, desired: 0 | 1 | null): Promise<void> {
    if (desired === null) return playPause(this.studio);
    return playPause(this.studio, desired === 1 ? "play" : "pause");
  }
}
