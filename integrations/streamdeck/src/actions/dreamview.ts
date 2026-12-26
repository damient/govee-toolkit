import streamDeck from "@elgato/streamdeck";

import { dreamview, isRunning } from "../commands/dreamview.ts";
import type { Mode } from "../studio/model.ts";
import type { Studio } from "../studio/studio.ts";
import { type Look, StudioKey, wantedOf } from "./base.ts";

const modeOf = (value: string | undefined): Mode => (value === "music" ? "music" : "screen");

export class DreamviewKey extends StudioKey<{ power: string; mode: string }> {
  constructor(studio: Studio) {
    super("dreamview", studio);
  }

  look({ mode, power }: { power?: string; mode?: string }): Look {
    // A key that only stops takes a run in any mode.
    if (power === "off") return { state: isRunning(this.studio, null) ? 1 : 0, title: streamDeck.i18n.translate("Stop") };
    return { state: isRunning(this.studio, modeOf(mode)) ? 1 : 0, title: streamDeck.i18n.translate(modeOf(mode) === "music" ? "Music" : "Screen") };
  }

  press({ mode, power }: { power?: string; mode?: string }, desired: 0 | 1 | null): Promise<void> {
    return dreamview(this.studio, modeOf(mode), wantedOf(power, desired));
  }
}
