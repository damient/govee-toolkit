import { element } from "../../core/dom.ts";
import { icon } from "../icon/icon.ts";
import { tooltip } from "../tooltip/tooltip.ts";

export interface ButtonSpec {
  primary?: boolean;
  /** The size of the title row and of a toolbar. */
  small?: boolean;
  before?: string;
  after?: string;
}

/** The size does not depend on the parent. */
export function button(label: string, spec: ButtonSpec = {}): HTMLButtonElement {
  const classes = ["button", spec.primary === true ? "primary" : "", spec.small === true ? "xs" : ""];
  const node = element("button", classes.filter(Boolean).join(" "));
  node.type = "button";
  if (spec.before !== undefined) node.append(icon(spec.before));
  node.append(label);
  if (spec.after !== undefined) node.append(icon(spec.after));
  return node;
}

/** `label` is its name and its tooltip. `round` gives it a border. */
export function iconButton(d: string, label: string, spec: { round?: boolean } = {}): HTMLButtonElement {
  const node = element("button", spec.round === true ? "icon-button round" : "icon-button");
  node.type = "button";
  node.setAttribute("aria-label", label);
  node.append(icon(d));
  tooltip(node, label);
  return node;
}
