// The rows of the settings: a label, a help badge, the control and the line of its message.

import { errorLine } from "./model.ts";
import { fill, range } from "../../components/range/range.ts";
import { element } from "../../core/dom.ts";
import { help } from "../../components/help/help.ts";

export interface Row {
  label: string;
  control: HTMLElement;
  hint?: string;
  /** The name of the field in a message of the server. */
  name?: string;
}

export function row(spec: Row): HTMLLIElement {
  const li = element("li", "dreamview-row");
  const label = element("span", "grow");
  label.append(spec.label);
  if (spec.hint !== undefined) label.append(help(spec.hint));
  li.append(label, spec.control);
  if (spec.name !== undefined) li.append(errorLine(spec.name));
  return li;
}

export function list(...rows: HTMLLIElement[]): HTMLUListElement {
  const node = element("ul", "list");
  node.append(...rows);
  return node;
}

export function section(title: string, ...parts: HTMLElement[]): HTMLElement {
  const node = element("section", "dreamview-section");
  node.append(element("h2", "section-title", title), ...parts);
  return node;
}

export interface Slider {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  /** The text of the value beside the slider. */
  show: (value: number) => string;
  change: (value: number) => void;
}

/** A slider with its value beside it. */
export function slider(spec: Slider): HTMLElement {
  const box = element("span", "dreamview-slider");
  const input = range("", spec.label);
  input.min = String(spec.min);
  input.max = String(spec.max);
  input.step = String(spec.step);
  input.value = String(spec.value);
  const value = element("output", "dreamview-value", spec.show(spec.value));
  fill(input);
  input.addEventListener("input", () => {
    const next = Number(input.value);
    fill(input);
    value.textContent = spec.show(next);
    spec.change(next);
  });
  box.append(input, value);
  return box;
}

export function toggle(label: string, on: boolean, change: (on: boolean) => void): HTMLButtonElement {
  const node = element("button", "switch");
  node.type = "button";
  node.setAttribute("role", "switch");
  node.setAttribute("aria-label", label);
  node.setAttribute("aria-checked", String(on));
  node.addEventListener("click", () => {
    const next = node.getAttribute("aria-checked") !== "true";
    node.setAttribute("aria-checked", String(next));
    change(next);
  });
  return node;
}

export function select(
  label: string,
  options: HTMLOptionElement[] | HTMLOptGroupElement[],
  value: string,
  change: (value: string) => void,
): HTMLSelectElement {
  const node = element("select", "");
  node.setAttribute("aria-label", label);
  node.append(...options);
  node.value = value;
  node.addEventListener("change", () => {
    change(node.value);
  });
  return node;
}

export const option = (value: string, text: string): HTMLOptionElement => new Option(text, value);

export const percent = (value: number): string => `${String(Math.round(value))}%`;
