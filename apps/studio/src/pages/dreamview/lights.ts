// The lights of DreamView: the state of each, and the colors that it shows now.

import type { Light, LightState } from "../../core/dreamview.ts";
import { type Key, t } from "../../core/i18n.ts";
import { list, row, section } from "./fields.ts";
import { element } from "../../core/dom.ts";
import { tooltip } from "../../components/tooltip/tooltip.ts";
import { more } from "../../components/fault/fault.ts";
import { status } from "../../core/control.ts";
import { choose, chosen, pickable } from "./pick.ts";

const STATES: Record<LightState, { label: Key; hint: Key | null }> = {
  ok: { label: "dreamview.light.ok", hint: null },
  unreachable: { label: "dreamview.light.unreachable", hint: "dreamview.light.unreachable.help" },
  no_lan: { label: "dreamview.light.no_lan", hint: "dreamview.light.no_lan.help" },
  no_color: { label: "dreamview.light.no_color", hint: "dreamview.light.no_color.help" },
};

/** The strips of the lights on the screen, by device ID. */
const strips = new Map<string, HTMLElement>();

/** The answers of the lights to a read of their state while DreamView is off, by device ID. */
export type Reach = Map<string, boolean>;

/**
 * The state that the row shows. While DreamView runs, the server knows it. While it is off, a light that the server
 * can take is ready once it answers a read of its state.
 */
function shownState(light: Light, on: boolean, reached: boolean | undefined): LightState | "checking" {
  if (on || light.state !== "ok") return light.state;
  if (reached === undefined) return "checking";
  return reached ? "ok" : "unreachable";
}

/** The words of the state: the label, the rate of a live light, and the hint. */
function wordsOf(light: Light, on: boolean, shown: LightState | "checking"): string {
  if (shown === "checking") return t("dreamview.light.checking");
  const words = STATES[shown];
  let text = t(shown === "ok" && !on ? "dreamview.light.ready" : words.label);
  if (shown === "ok" && light.rate !== null)
    text += ` · ${t("dreamview.light.rate", { rate: String(Math.round(light.rate)) })}`;
  return words.hint === null ? text : `${text}. ${t(words.hint)}`;
}

/** A green dot for a light that answers, a gray one otherwise. Its tooltip gives the state. */
function state(light: Light, on: boolean, shown: LightState | "checking"): HTMLElement {
  const box = element("span", "dreamview-state");
  const words = wordsOf(light, on, shown);
  const dot = element("span", `dreamview-dot ${shown === "ok" ? "online" : shown}`);
  dot.tabIndex = 0;
  dot.setAttribute("role", "img");
  dot.setAttribute("aria-label", words);
  tooltip(dot, words);
  const details = light.error === null ? null : more(new Error(light.error));
  box.append(...(details === null ? [] : [details]), dot);
  return box;
}

/** The name of the light. Before a start, a pickable light gets a box that adds it to the start or takes it out. */
function nameOf(light: Light, on: boolean, all: string[], picked: () => void): HTMLElement {
  if (on || !pickable(light)) return element("span", "grow dreamview-name", light.name);
  const label = element("label", "grow dreamview-name dreamview-pick");
  const box = element("input", "");
  Object.assign(box, { type: "checkbox", checked: chosen(light.device) });
  box.addEventListener("change", () => {
    if (choose(light.device, box.checked, all)) picked();
    else box.checked = true;
  });
  label.append(box, element("span", "", light.name));
  return label;
}

function line(light: Light, on: boolean, sku: string, shown: LightState | "checking", pick: Pick): HTMLLIElement {
  const li = element("li", "dreamview-light");
  li.append(nameOf(light, on, pick.all, pick.picked), element("span", "dreamview-sku", sku));
  li.append(state(light, on, shown));
  return li;
}

interface Pick {
  /** The device IDs of the lights that show a box. */
  all: string[];
  /** Runs after a change of the lights of a start. */
  picked: () => void;
}

/**
 * The section of the lights, closed at the first draw. Its title gives the chosen lights that answer over the chosen
 * lights that DreamView can take. `on` is a running DreamView. Empty `lights` gives the text of a DreamView that has not started.
 * `skus` gives the SKU of each light by device ID. `picked` runs after a change of the lights of a start.
 */
export function lightsSection(
  lights: Light[],
  on: boolean,
  skus: Map<string, string>,
  reach: Reach,
  picked: () => void,
): HTMLElement {
  for (const light of lights) countZones(light.device, light.zones);
  const pick: Pick = { all: lights.filter((light) => pickable(light)).map((light) => light.device), picked };
  const shown = lights.map((light) => shownState(light, on, reach.get(light.device)));
  const rows =
    lights.length > 0
      ? lights.map((light, index) => line(light, on, skus.get(light.device) ?? "", shown[index] ?? "checking", pick))
      : [row({ label: t("dreamview.lights.empty"), control: element("span", ""), hint: t("dreamview.lights.help") })];
  const taken = (light: Light): boolean => on || chosen(light.device);
  const live = lights.filter((light, index) => shown[index] === "ok" && taken(light)).length;
  const usable = lights.filter((light) => light.state === "ok" && taken(light)).length;
  return section("lights", `${t("dreamview.lights")} (${String(live)}/${String(usable)})`, false, list(...rows));
}

/**
 * The colors that each live light shows now, one card per light under the view on the left. `showColors` paints them.
 * `skus` gives the SKU of each light by device ID.
 */
export function liveView(lights: Light[], skus: Map<string, string>): HTMLElement {
  strips.clear();
  const box = element("ul", "dreamview-live");
  const rows = lights
    .filter((light) => light.state === "ok")
    .map((light) => {
      const li = element("li", "dreamview-live-light");
      const strip = element("span", "dreamview-strip");
      strip.setAttribute("aria-hidden", "true");
      strips.set(light.device, strip);
      const top = element("div", "dreamview-live-head");
      top.append(element("span", "dreamview-name", light.name), element("span", "dreamview-sku", skus.get(light.device) ?? ""));
      li.append(top, strip);
      return li;
    });
  box.append(...rows);
  return box;
}

/** Read the state of each light that `reach` does not hold, and call `answered` after each answer. */
export function probe(lights: Light[], reach: Reach, signal: AbortSignal, answered: () => void): void {
  for (const light of lights) {
    if (light.state !== "ok" || reach.has(light.device)) continue;
    status(light.device, false, signal).then(
      (found) => {
        if (signal.aborted) return;
        reach.set(light.device, found !== null);
        answered();
      },
      () => {
        if (signal.aborted) return;
        reach.set(light.device, false);
        answered();
      },
    );
  }
}

/** The zone count of each light, from the status or from the preview. */
const counts = new Map<string, number>();

export const zoneCount = (id: string): number | undefined => counts.get(id);

let counted = (_id: string): void => {};

/** Call `listener` when the status or the preview gives the zone count of a light for the first time. One listener at a time. */
export function onCount(listener: (id: string) => void): void {
  counted = listener;
}

function countZones(id: string, zones: number | null): void {
  if (zones === null || zones === 0 || counts.get(id) === zones) return;
  counts.set(id, zones);
  counted(id);
}

/** A byte taken as linear light, encoded in sRGB. */
function encode(byte: number): number {
  const linear = byte / 255;
  const srgb = linear <= 0.003_130_8 ? linear * 12.92 : 1.055 * linear ** (1 / 2.4) - 0.055;
  return Math.round(srgb * 255);
}

/**
 * The color on the screen of a zone that the light shows at `hex`. A byte sets the duty cycle of an LED, which is linear
 * in light, and a screen byte is gamma encoded: a zone at 12 is visible on the light and black on the screen. The color
 * takes the byte as linear light and encodes it in sRGB. No device file measures the response of the LEDs: this is a choice.
 */
function onScreen(hex: string): string {
  const value = Number.parseInt(hex.slice(1), 16);
  if (hex.length !== 7 || Number.isNaN(value)) return hex;
  const [r, g, b] = [16, 8, 0].map((shift) => encode((value >> shift) & 0xff));
  return `rgb(${String(r)}, ${String(g)}, ${String(b)})`;
}

/** Paint the strip of each light with the colors of its zones. */
export function showColors(colors: Record<string, string[]>): void {
  for (const [id, zones] of Object.entries(colors)) countZones(id, zones.length);
  for (const [id, strip] of strips) {
    const zones = colors[id] ?? [];
    if (strip.childElementCount !== zones.length) strip.replaceChildren(...zones.map(() => element("i", "")));
    zones.forEach((color, index) => {
      const zone = strip.children[index];
      if (zone instanceof HTMLElement) zone.style.background = onScreen(color);
    });
  }
}
