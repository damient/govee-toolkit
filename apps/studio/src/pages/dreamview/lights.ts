// The lights of DreamView: the state of each, and the colors that it shows now.

import type { Light, LightState } from "../../core/dreamview.ts";
import { type Key, t } from "../../core/i18n.ts";
import { changed, model } from "./model.ts";
import { list, percent, row, section, slider } from "./fields.ts";
import { element } from "../../core/dom.ts";
import { help } from "../../components/help/help.ts";
import { more } from "../../components/fault/fault.ts";

const STATES: Record<LightState, { label: Key; hint: Key | null }> = {
  ok: { label: "dreamview.light.ok", hint: null },
  unreachable: { label: "dreamview.light.unreachable", hint: "dreamview.light.unreachable.help" },
  no_lan: { label: "dreamview.light.no_lan", hint: "dreamview.light.no_lan.help" },
  no_segments: { label: "dreamview.light.no_segments", hint: "dreamview.light.no_segments.help" },
};

/** The strips of the lights on the screen, by device ID. */
const strips = new Map<string, HTMLElement>();

function state(light: Light, on: boolean): HTMLElement {
  const box = element("span", `dreamview-state ${light.state}`);
  const words = STATES[light.state];
  box.append(t(light.state === "ok" && !on ? "dreamview.light.ready" : words.label));
  if (light.state === "ok" && light.rate !== null)
    box.append(` · ${t("dreamview.light.rate", { rate: String(Math.round(light.rate)) })}`);
  if (words.hint !== null) box.append(help(t(words.hint)));
  const details = light.error === null ? null : more(new Error(light.error));
  if (details !== null) box.append(details);
  return box;
}

function line(light: Light, on: boolean): HTMLLIElement {
  const li = element("li", "dreamview-light");
  li.append(element("span", "grow dreamview-name", light.name));
  if (on) {
    const strip = element("span", "dreamview-strip");
    strip.setAttribute("aria-hidden", "true");
    strips.set(light.device, strip);
    li.append(strip);
  }
  li.append(state(light, on));
  return li;
}

/** The section of the lights. `on` is a running DreamView. Empty `lights` gives the text of a DreamView that has not started. */
export function lightsSection(lights: Light[], on: boolean): HTMLElement {
  strips.clear();
  for (const light of lights) countZones(light.device, light.zones);
  const level = model();
  const brightness = row({
    label: t("dreamview.brightness"),
    control: slider({
      label: t("dreamview.brightness"),
      min: 0,
      max: 100,
      step: 1,
      value: level.brightness,
      show: percent,
      change: (value) => {
        model().brightness = value;
        changed();
      },
    }),
    name: "brightness",
  });
  const rows =
    lights.length > 0
      ? lights.map((light) => line(light, on))
      : [row({ label: t("dreamview.lights.empty"), control: element("span", ""), hint: t("dreamview.lights.help") })];
  return section(t("dreamview.lights"), list(...rows, brightness));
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

/** Paint the strip of each light with the colors of its zones. */
export function showColors(colors: Record<string, string[]>): void {
  for (const [id, zones] of Object.entries(colors)) countZones(id, zones.length);
  for (const [id, strip] of strips) {
    const zones = colors[id] ?? [];
    if (strip.childElementCount !== zones.length) strip.replaceChildren(...zones.map(() => element("i", "")));
    zones.forEach((color, index) => {
      const zone = strip.children[index];
      if (zone instanceof HTMLElement) zone.style.background = color;
    });
  }
}
