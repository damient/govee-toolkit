// The warning button of a stage: its list shows the lights and the effects that stopped while the player plays.

import "./faults.css";
import { ALERT, icon } from "../../../components/icon/icon.ts";
import { lightFault, more } from "../../../components/fault/fault.ts";
import type { Library } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import { label } from "../layout/model.ts";
import { place, tooltip } from "../../../components/tooltip/tooltip.ts";
import { t } from "../../../core/i18n.ts";

interface Fault {
  light: string | null;
  effect: string | null;
  error: string;
}

const text = (value: unknown): string | null => (typeof value === "string" ? value : null);
const isBag = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);

function read(list: unknown[]): Fault[] {
  const seen = new Map<string, Fault>();
  for (const item of list) {
    if (!isBag(item)) continue;
    const fault = { light: text(item["light"]), effect: text(item["effect"]), error: text(item["error"]) ?? "" };
    seen.set(`${fault.light ?? ""}\n${fault.effect ?? ""}`, fault);
  }
  return [...seen.values()];
}

/** The name of `id` (`<module id>/<effect id>`) in the Library, or the id. */
function effectName(library: Library | null, id: string): string {
  const [module, effect] = id.split("/");
  const found = library?.effects.find((m) => m.id === module)?.effects.find((e) => e.id === effect);
  return found?.name ?? id;
}

function sentence(fault: Fault, library: Library | null): string {
  if (fault.effect !== null) return t("stage.fault.effect", { name: effectName(library, fault.effect) });
  if (fault.light !== null) return t("stage.fault.light", { name: label(fault.light) });
  return t("stage.fault.other");
}

export interface FaultButton {
  root: HTMLElement;
  /** Takes the `faults` of a player state. The button stays hidden while the list is empty. */
  update: (faults: unknown[]) => void;
}

/** Esc, a click elsewhere and a scroll close the list. */
export function faultButton(library: Library | null): FaultButton {
  const root = element("span", "stage-faults");
  root.hidden = true;
  const button = element("button", "icon-button stage-faults-button");
  button.type = "button";
  button.setAttribute("aria-haspopup", "true");
  button.setAttribute("aria-expanded", "false");
  button.append(icon(ALERT));
  tooltip(button, t("stage.faults"));
  const list = element("ul", "stage-faults-list");
  list.hidden = true;
  root.append(button, list);
  const outside = (event: Event): void => {
    if (!(event.target instanceof Node && root.contains(event.target))) show(false);
  };
  function show(open: boolean): void {
    list.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
    const listen = open ? document.addEventListener.bind(document) : document.removeEventListener.bind(document);
    listen("pointerdown", outside, true);
    listen("scroll", outside, true);
    if (open) place(button, list);
  }
  button.addEventListener("click", () => {
    show(list.hidden === true);
  });
  root.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || list.hidden === true) return;
    show(false);
    button.focus();
  });
  let shown = "";
  const update = (raw: unknown[]): void => {
    const faults = read(raw);
    const key = JSON.stringify(faults);
    if (key === shown) return;
    shown = key;
    root.hidden = faults.length === 0;
    if (faults.length === 0) show(false);
    list.replaceChildren(...faults.map((fault) => {
      const row = element("li", "stage-fault", sentence(fault, library));
      const toggle = more(lightFault(fault.error));
      if (toggle) row.append(" ", toggle);
      return row;
    }));
    if (faults.some((fault) => fault.light !== null && fault.effect === null)) list.append(element("li", "stage-faults-hint", t("stage.faults.hint")));
    if (list.hidden !== true) place(button, list);
  };
  return { root, update };
}
