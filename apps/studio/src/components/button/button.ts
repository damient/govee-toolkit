import { element } from "../../core/dom.ts";
import { icon } from "../icon/icon.ts";

export interface ButtonSpec {
  /** The filled button of the main action. */
  primary?: boolean;
  /** The size of the title row and of a toolbar. */
  small?: boolean;
  /** The `d` attribute of an icon before the label. */
  before?: string;
  /** The `d` attribute of an icon after the label. */
  after?: string;
}

/** A text button with the styles of `.button` in `controls.css`. The size does not depend on the parent. */
export function button(label: string, spec: ButtonSpec = {}): HTMLButtonElement {
  const classes = ["button", spec.primary === true ? "primary" : "", spec.small === true ? "xs" : ""];
  const node = element("button", classes.filter(Boolean).join(" "));
  node.type = "button";
  if (spec.before !== undefined) node.append(icon(spec.before));
  node.append(label);
  if (spec.after !== undefined) node.append(icon(spec.after));
  return node;
}
