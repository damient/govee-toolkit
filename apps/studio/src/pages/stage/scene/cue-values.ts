// The values of a cue, in four groups: power, brightness, the look and the
// gradient. A control shows only when every light of the cue takes it.

import { LOOK_KEYS, lookTabs } from "./cue-look-tabs.ts";
import { slider, switchRow } from "../../home/panel/fields.ts";
import type { Common } from "./cue-lights.ts";
import type { CueSet } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import { select } from "./params.ts";
import { t } from "../../../core/i18n.ts";

/** What the values change: `edit` takes the new `set`, or answers `false` for a set with no value. */
export interface Values {
  set: CueSet;
  common: Common;
  edit: (next: CueSet) => boolean;
  fail: (failure: unknown) => void;
}

const KEEP = "";

/** Keep, On or Off, for `power` and `gradient`. A change that `change` refuses shows the value before it again. */
function threeWay(name: string, value: boolean | undefined, change: (next: boolean | undefined) => boolean): HTMLElement {
  const box = element("label", "stage-field wide");
  const options: [string, string][] = [[KEEP, t("stage.cue.keep")], ["on", t("stage.cue.on")], ["off", t("stage.cue.off")]];
  let shown = value === undefined ? KEEP : value ? "on" : "off";
  const list = select(options, shown, (next) => {
    if (change(next === KEEP ? undefined : next === "on")) shown = next;
    else list.value = shown;
  });
  box.append(element("span", "stage-field-name", name), list);
  return box;
}

const without = (set: CueSet, keys: readonly string[]): CueSet =>
  Object.fromEntries(Object.entries(set).filter(([key]) => !keys.includes(key)));

function brightness(values: Values, range: [number, number]): HTMLElement {
  const box = element("div", "stage-section");
  const name = t("panel.brightness");
  let level = values.set.brightness ?? range[1];
  const bar = slider(null, name, range, level, (next) => {
    level = next;
    values.edit({ ...values.set, brightness: next });
  });
  bar.row.hidden = values.set.brightness === undefined;
  const toggle = switchRow(name, !bar.row.hidden, (on) => {
    const next = on ? { ...values.set, brightness: level } : without(values.set, ["brightness"]);
    if (!values.edit(next)) return;
    toggle.set(on);
    bar.row.hidden = !on;
  });
  box.append(toggle.row, bar.row);
  return box;
}

/** The switch shows the tabs. A pick in a tab sets the look, and the switch off clears it. */
function look(values: Values): HTMLElement | null {
  const pick = (next: CueSet): void => {
    values.edit({ ...without(values.set, LOOK_KEYS), ...next });
  };
  const tabs = lookTabs(values.set, values.common, pick, values.fail);
  if (tabs === null) return null;
  const box = element("div", "stage-section");
  tabs.hidden = !LOOK_KEYS.some((key) => key in values.set);
  const toggle = switchRow(t("stage.cue.look"), !tabs.hidden, (on) => {
    if (!on && !values.edit(without(values.set, LOOK_KEYS))) return;
    toggle.set(on);
    tabs.hidden = !on;
  });
  box.append(toggle.row, tabs);
  return box;
}

/** The controls of the values of a cue. `values.set` follows each edit. */
export function cueValues(values: Values): HTMLElement[] {
  const error = element("p", "stage-field-error", t("stage.cue.empty"));
  error.hidden = true;
  const edit = values.edit;
  values.edit = (next) => {
    const ok = edit(next);
    error.hidden = ok;
    if (ok) values.set = next;
    return ok;
  };
  const power = threeWay(t("stage.cue.power"), values.set.power, (on) =>
    values.edit(on === undefined ? without(values.set, ["power"]) : { ...values.set, power: on }),
  );
  const { range, gradient } = values.common;
  const nodes = [power, error, range === null ? null : brightness(values, range), look(values)];
  if (gradient)
    nodes.push(
      threeWay(t("panel.gradient"), values.set.gradient, (on) =>
        values.edit(on === undefined ? without(values.set, ["gradient"]) : { ...values.set, gradient: on }),
      ),
    );
  return nodes.filter((node) => node !== null);
}
