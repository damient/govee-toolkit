import "./range.css";
import { element } from "../../core/dom.ts";

/** A slider with the knob that every slider of Studio shares. `className` adds `range-bar` when the parent draws the track. */
export function range(className: string, label: string): HTMLInputElement {
  const input = element("input", `range ${className}`);
  input.type = "range";
  input.setAttribute("aria-label", label);
  return input;
}

/** Paint the track up to the value. Call it after each change of the value, also from code. */
export function fill(input: HTMLInputElement): void {
  const low = Number(input.min || 0);
  const high = Number(input.max || 100);
  const share = high > low ? ((Number(input.value) - low) / (high - low)) * 100 : 0;
  input.style.setProperty("--fill", `${share}%`);
}
