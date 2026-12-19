import "./line.css";
import { element } from "../../core/dom.ts";
import { icon } from "../icon/icon.ts";

/** What a field shows inside on its left: a short text such as an axis letter, or an icon with its name. */
export type Mark = { text: string } | { icon: string; name: string };

/** One setting on one line: `name` on the left, `controls` on the right, side by side. */
export function line(name: string, ...controls: HTMLElement[]): HTMLElement {
  const row = element("div", "line");
  const box = element("div", "line-controls");
  box.append(...controls);
  row.append(element("span", "line-name", name), box);
  return row;
}

/** `input` with `mark` inside it on the left. An icon gives its name to the input and to a tooltip. */
export function inset(mark: Mark, input: HTMLInputElement | HTMLSelectElement): HTMLLabelElement {
  const box = element("label", "inset");
  const sign = element("span", "inset-mark");
  sign.setAttribute("aria-hidden", "true");
  if ("icon" in mark) {
    sign.append(icon(mark.icon));
    box.title = mark.name;
    input.setAttribute("aria-label", mark.name);
  } else sign.textContent = mark.text;
  box.append(sign, input);
  return box;
}

/** A group title, and buttons at its right that act on the whole group. */
export interface Heading {
  title: string;
  actions: HTMLElement[];
}

/** A titled group of lines, apart from the group before it. */
export function group(heading: string | Heading, ...rows: HTMLElement[]): HTMLElement {
  const { title, actions } = typeof heading === "string" ? { title: heading, actions: [] } : heading;
  const head = element("div", "line-group-head");
  head.append(element("h3", "line-group-title", title), ...actions);
  const box = element("div", "line-group");
  box.append(head, ...rows);
  return box;
}
