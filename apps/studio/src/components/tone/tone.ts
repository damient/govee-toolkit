import "./tone.css";
import { element } from "../../core/dom.ts";

/** A pill with a number and a dot for each color. The caller sets `aria-pressed` and the click. */
export function toneButton(colors: readonly string[], place: number, label: string): HTMLButtonElement {
  const button = element("button", "tone");
  button.type = "button";
  button.setAttribute("aria-label", label);
  const dots = element("span", "tone-dots");
  for (const color of colors) {
    const dot = element("span", "tone-dot");
    dot.style.background = color;
    dots.append(dot);
  }
  button.append(element("span", "tone-place", String(place + 1)), dots);
  return button;
}
