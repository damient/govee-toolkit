// The rows of the settings: a label, a help badge, the control and the line of its message.

import { changed, errorLine, model } from "./model.ts";
import { fill, range } from "../../components/range/range.ts";
import { element } from "../../core/dom.ts";
import { help } from "../../components/help/help.ts";
import { t } from "../../core/i18n.ts";

export interface Row {
  /** No label: the control alone, when the title of the block names it. */
  label?: string;
  control: HTMLElement;
  hint?: string;
  /** The name of the field in a message of the server. */
  name?: string;
  /** The control on the line of the label, in place of under it. */
  inline?: boolean;
}

export function row(spec: Row): HTMLLIElement {
  const li = element("li", spec.inline === true ? "dreamview-row inline" : "dreamview-row");
  if (spec.label !== undefined) {
    const label = element("span", "grow");
    label.append(spec.label);
    if (spec.hint !== undefined) label.append(help(spec.hint));
    li.append(label);
  }
  li.append(spec.control);
  if (spec.name !== undefined) li.append(errorLine(spec.name));
  return li;
}

/** A row with the switch first and its label beside it. */
export function switchRow(spec: Row): HTMLLIElement {
  const li = row(spec);
  li.classList.add("switch-row");
  li.prepend(spec.control);
  return li;
}

export function list(...rows: HTMLLIElement[]): HTMLUListElement {
  const node = element("ul", "list");
  node.append(...rows);
  return node;
}

/** The open state of each block, by its key, for the life of the page. */
const opened = new Map<string, boolean>();

/** The title of a block, with the text of its help badge. */
export interface Heading {
  text: string;
  hint: string;
}

/**
 * A block of the panel that the user opens and closes by its title. `key` keeps its state when the panel draws again.
 * `open` is the state at the first draw.
 */
export function section(key: string, title: string | Heading, open: boolean, ...parts: HTMLElement[]): HTMLDetailsElement {
  const node = element("details", "dreamview-section");
  node.open = opened.get(key) ?? open;
  const head = element("summary", "dreamview-head");
  const heading = element("h2", "section-title", typeof title === "string" ? title : title.text);
  if (typeof title !== "string") heading.append(help(title.hint));
  head.append(heading);
  // A tap on the help badge opens its tooltip, not the block.
  head.addEventListener("click", (event) => {
    if (event.target instanceof Element && event.target.closest(".help") !== null) event.preventDefault();
  });
  const body = element("div", "dreamview-body");
  body.append(...parts);
  node.append(head, body);
  node.addEventListener("toggle", () => {
    opened.set(key, node.open);
  });
  return node;
}

/** A block that does not close: its title, with `control` on the right. `name` is the field of a message of the server. */
export function bar(title: string | Heading, control: HTMLElement, name: string, ...parts: HTMLElement[]): HTMLElement {
  const node = element("section", "dreamview-section");
  const head = element("div", "dreamview-head static");
  const heading = element("h2", "section-title", typeof title === "string" ? title : title.text);
  if (typeof title !== "string") heading.append(help(title.hint));
  head.append(heading, control);
  node.append(head, errorLine(name));
  if (parts.length > 0) {
    const body = element("div", "dreamview-body");
    body.append(...parts);
    node.append(body);
  }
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
  options: (HTMLOptionElement | HTMLOptGroupElement)[],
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

/** The brightness of every light, in percent. Both modes show it. */
export function brightnessRow(): HTMLLIElement {
  return row({
    label: t("dreamview.brightness"),
    control: slider({
      label: t("dreamview.brightness"),
      min: 0,
      max: 100,
      step: 1,
      value: model().brightness,
      show: percent,
      change: (value) => {
        model().brightness = value;
        changed();
      },
    }),
    name: "brightness",
  });
}
