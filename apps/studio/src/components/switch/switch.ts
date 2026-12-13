import { element } from "../../core/dom.ts";

/** A switch with no click handler. Give `label`, or set `aria-labelledby` on the result. */
export function switchButton(on: boolean, label?: string): HTMLButtonElement {
  const node = element("button", "switch");
  node.type = "button";
  node.setAttribute("role", "switch");
  if (label !== undefined) node.setAttribute("aria-label", label);
  node.setAttribute("aria-checked", String(on));
  return node;
}

/** A switch that flips on a click and gives `change` the new value. */
export function toggle(on: boolean, change: (on: boolean) => void, label?: string): HTMLButtonElement {
  const node = switchButton(on, label);
  node.addEventListener("click", () => {
    const next = node.getAttribute("aria-checked") !== "true";
    node.setAttribute("aria-checked", String(next));
    change(next);
  });
  return node;
}
