import { clamp } from "../../../core/math.ts";
import { element } from "../../../core/dom.ts";
import { range } from "../../../components/range/range.ts";
import type { Status } from "../../../core/control.ts";
import type { White } from "./color.ts";
import { t } from "../../../core/i18n.ts";

export interface Switch {
  row: HTMLElement;
  set(on: boolean): void;
}

export function switchRow(text: string, on: boolean, click: (on: boolean) => void): Switch {
  const row = element("label", "panel-row panel-switch");
  const button = element("button", "switch");
  button.type = "button";
  button.setAttribute("role", "switch");
  const set = (next: boolean): void => {
    button.setAttribute("aria-checked", String(next));
  };
  button.addEventListener("click", () => {
    click(button.getAttribute("aria-checked") !== "true");
  });
  set(on);
  row.append(button, element("span", "panel-label", text));
  return { row, set };
}

export interface Slider {
  row: HTMLElement;
  track: HTMLElement;
  /** Sends nothing. */
  set: (level: number) => void;
}

/** A value out of the bounds shows at the nearest bound. A `null` text names the slider for a screen reader only. */
export function slider(
  text: string | null,
  name: string,
  [low, high]: [number, number],
  level: number | null,
  change: (level: number) => void,
): Slider {
  const row = element("label", text === null ? "panel-field" : "panel-slider");
  const track = element("span", "home-swatch panel-track");
  const input = range("home-level range-bar", name);
  input.min = String(low);
  input.max = String(high);
  input.value = String(clamp(level ?? high, [low, high]));
  input.addEventListener("input", () => {
    change(Number(input.value));
  });
  track.append(input);
  if (text !== null) row.append(element("span", "panel-label", text));
  row.append(track);
  const set = (next: number): void => {
    input.value = String(clamp(next, [low, high]));
  };
  return { row, track, set };
}

/** The white temperature slider, or `null` when the mode has none. The white swatch sends its value. */
export function whiteSlider(state: Status, send: (kelvin: number) => void): White | null {
  const bounds = state.features.colorTemp;
  if (bounds === null) return null;
  const on = state.kelvin !== null && state.kelvin > 0;
  let kelvin = on && state.kelvin !== null ? state.kelvin : Math.round((bounds[0] + bounds[1]) / 2);
  const { row, track, set } = slider(null, t("panel.white"), bounds, kelvin, (value) => {
    kelvin = value;
    send(kelvin);
  });
  track.classList.add("panel-white");
  return {
    row,
    on,
    pick: () => {
      send(kelvin);
    },
    kelvin: () => kelvin,
    set: (value) => {
      kelvin = value;
      set(value);
    },
  };
}
