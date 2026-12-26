import "./panel.css";
import { BASE, ColorPart, startColor } from "./color.ts";
import { type Lit, type Look, commonLook, whiteBounds } from "../../../core/look-all.ts";
import { whiteSlider } from "./fields.ts";

/** The colors, the favorites and the white of the light panel, for many lights. `null` when none of them takes a look. */
export function lookPicker(lights: Lit[], send: (look: Look) => void, failed: (failure: unknown) => void): HTMLElement | null {
  const shown = commonLook(lights);
  const white = whiteSlider(whiteBounds(lights), shown?.kind === "white" ? shown.kelvin : null, (value) => {
    send({ kelvin: value });
  });
  if (!lights.some((light) => light.state.features.color)) return white?.row ?? null;
  const start = startColor(shown?.kind === "color" ? shown.hex : null);
  const marked = shown?.kind === "color" || shown?.kind === "white";
  const pick = (color: string): void => {
    send({ color });
  };
  return new ColorPart(start, pick, failed, white, false, BASE, marked).node;
}
