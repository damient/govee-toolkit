import { type Power, isLit, power } from "../commands/power.ts";
import type { Studio } from "../studio/studio.ts";
import { type Look, StudioKey } from "./base.ts";

export class PowerKey extends StudioKey<{ power: string }> {
  constructor(studio: Studio) {
    super("power", studio);
  }

  look(): Look {
    return { state: isLit(this.studio) ? 1 : 0 };
  }

  press(settings: { power?: string }, desired: 0 | 1 | null): Promise<void> {
    if (desired !== null) return power(this.studio, desired === 1 ? "on" : "off");
    const wanted: Power = settings.power === "on" || settings.power === "off" ? settings.power : "toggle";
    return power(this.studio, wanted);
  }
}
