import { type Look as LightLook, show } from "../commands/look.ts";
import type { Studio } from "../studio/studio.ts";
import type { Swatch } from "../swatch.ts";
import { type Look, StudioKey } from "./base.ts";
import { type RoomSettings, roomTitle } from "./power.ts";

interface ColorSettings extends RoomSettings {
  /** `white` or `color`. */
  look: string;
  color: string;
  kelvin: string;
}

const KELVIN = 2700;
const COLOR = "#ff3d00";

function lookOf({ look, color = "", kelvin }: Partial<ColorSettings>): LightLook {
  if (look === "color") return { color: /^#[\da-f]{6}$/iu.test(color) ? color : COLOR };
  const value = Number(kelvin);
  return { kelvin: value >= 1000 && value <= 10_000 ? value : KELVIN };
}

export class ColorKey extends StudioKey<ColorSettings> {
  readonly #swatch: Swatch;

  constructor(studio: Studio, swatch: Swatch) {
    super("color", studio);
    this.#swatch = swatch;
  }

  look(settings: Partial<ColorSettings>): Look {
    const look = lookOf(settings);
    const title = roomTitle(this.studio, settings);
    const titled = title !== "";
    return { image: "color" in look ? this.#swatch.color(look.color, titled) : this.#swatch.white(look.kelvin, titled), title };
  }

  press(settings: Partial<ColorSettings>): Promise<void> {
    return show(this.studio, settings.room ?? "", lookOf(settings));
  }
}
