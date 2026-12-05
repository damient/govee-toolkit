import "../../components/light/light.css";
import { type Found, labelOf } from "../../core/api.ts";
import { type Added, identifyNearby } from "../../core/ble.ts";
import { t } from "../../core/i18n.ts";
import { familyIcon } from "../../components/family/family.ts";
import { loading } from "../../components/loading/loading.ts";
import { icon } from "../../components/icon/icon.ts";
import { statusMark } from "../../components/light/mark.ts";
import { element } from "../../core/dom.ts";
import { ONLINE, identifyButton } from "../setup/light.ts";
import { type Phase, progress } from "./progress.ts";

export type Scan = { kind: "scanning" } | { kind: "found" } | { kind: "failed"; failure: unknown };

export interface State {
  lights: Found[];
  scan: Scan;
  /** What the last `ble` scan heard, by device ID. */
  heard: Map<string, Added>;
  /** The lights that a scan heard once. A later scan does not select them again. */
  seen: Set<string>;
  selected: Set<string>;
  phases: Map<string, Phase>;
  running: boolean;
  /** An update ended: the page offers Done, and Retry for the lights that failed. */
  finished: boolean;
}

/** The lights that the user can still select. */
export const selectable = (state: State): boolean => !state.running && !state.finished;

function status(state: State, light: Found): HTMLElement | null {
  const heard = state.heard.get(light.id);
  if (state.scan.kind === "scanning") return statusMark(t("rejoin.scanning"), loading({ size: "s" }));
  if (heard === undefined) return state.scan.kind === "found" ? statusMark(t("rejoin.away"), icon(ONLINE)) : null;
  if (!heard.identify) return null;
  const button = identifyButton(() => identifyNearby(heard.endpoint), labelOf(light));
  button.disabled = state.running;
  return button;
}

function checkbox(state: State, light: Found, free: boolean, flip: (on: boolean) => void): HTMLInputElement {
  const check = element("input", "light-check");
  check.type = "checkbox";
  check.checked = state.selected.has(light.id);
  check.disabled = !free;
  check.setAttribute("aria-label", t("light.select", { name: labelOf(light) }));
  check.addEventListener("change", () => {
    flip(check.checked);
  });
  return check;
}

export function card(state: State, light: Found, draw: () => void): HTMLElement {
  const node = element("article", "light-card");
  const free = state.heard.has(light.id) && selectable(state);
  node.classList.toggle("selected", state.selected.has(light.id));
  node.classList.toggle("offline", state.scan.kind === "found" && !state.heard.has(light.id));
  const flip = (on: boolean): void => {
    if (on) state.selected.add(light.id);
    else state.selected.delete(light.id);
    draw();
  };
  node.addEventListener("click", (event) => {
    if (!free || event.composedPath().some((target) => target instanceof Element && target.matches("button, input"))) return;
    flip(!state.selected.has(light.id));
  });
  const top = element("div", "light-top");
  const shape = element("span", "light-icon");
  shape.append(familyIcon(light.family), checkbox(state, light, free, flip));
  top.append(shape, element("div", "light-sku", light.sku ?? ""));
  const mark = status(state, light);
  if (mark !== null) top.append(mark);
  const name = element("div", "light-name");
  name.append(element("span", "light-title", labelOf(light)));
  const phase = state.phases.get(light.id);
  if (phase !== undefined) name.append(progress(phase));
  node.append(top, name);
  return node;
}
