import { t } from "../../core/i18n.ts";
import { element } from "../../core/dom.ts";
import { type State } from "./card.ts";

/** Selects every light that the scan heard, or none when all of them are selected. */
export function allSwitch(state: State, enabled: boolean, draw: () => void): HTMLElement {
  const heard = [...state.heard.keys()];
  const all = heard.length > 0 && heard.every((id) => state.selected.has(id));
  const label = element("label", "rejoin-all");
  const toggle = element("button", "switch");
  toggle.type = "button";
  toggle.setAttribute("role", "switch");
  toggle.setAttribute("aria-checked", String(all));
  toggle.disabled = !enabled;
  toggle.addEventListener("click", () => {
    for (const id of heard) {
      if (all) state.selected.delete(id);
      else state.selected.add(id);
    }
    draw();
  });
  label.append(element("span", "", t("rejoin.all")), toggle);
  return label;
}
