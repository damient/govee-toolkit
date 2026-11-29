// One control per parameter type of the effect manifest.

import type { Param } from "../../../core/stage.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

/** What the choices of a control come from. */
export interface Choices {
  bands: string[];
  events: string[];
  /** `[device ID, label]` of the lights of the room. */
  lights: [string, string][];
}

type Set = (value: unknown) => void;

export function select(options: [string, string][], value: string, set: (value: string) => void): HTMLSelectElement {
  const node = element("select", "stage-select");
  for (const [key, text] of options) {
    const option = element("option", "", text);
    option.value = key;
    node.append(option);
  }
  if (!options.some(([key]) => key === value)) {
    const option = element("option", "", value);
    option.value = value;
    node.append(option);
  }
  node.value = value;
  node.addEventListener("change", () => {
    set(node.value);
  });
  return node;
}

export function number(value: number, set: (value: number) => void, spec: { min?: number; max?: number; step?: number }): HTMLInputElement {
  const input = element("input", "stage-input");
  input.type = "number";
  if (spec.min !== undefined) input.min = String(spec.min);
  if (spec.max !== undefined) input.max = String(spec.max);
  input.step = String(spec.step ?? "any");
  input.value = String(value);
  input.addEventListener("input", () => {
    const v = Number(input.value);
    if (input.value === "" || !Number.isFinite(v)) return;
    set(v);
  });
  return input;
}

/** A JSON text. A value that does not parse keeps its message beside the field. */
export function json(value: unknown, set: Set): HTMLElement {
  const box = element("div", "stage-json");
  const area = element("textarea", "stage-input stage-code");
  area.rows = 2;
  area.spellcheck = false;
  area.value = JSON.stringify(value ?? null);
  const error = element("p", "stage-field-error");
  error.hidden = true;
  area.addEventListener("change", () => {
    try {
      set(JSON.parse(area.value));
      error.hidden = true;
    } catch {
      error.textContent = t("stage.json.invalid");
      error.hidden = false;
    }
  });
  box.append(area, error);
  return box;
}

function toggle(value: boolean, set: Set): HTMLButtonElement {
  const node = element("button", "switch");
  node.type = "button";
  node.setAttribute("role", "switch");
  node.setAttribute("aria-checked", String(value));
  node.addEventListener("click", () => {
    const on = node.getAttribute("aria-checked") !== "true";
    node.setAttribute("aria-checked", String(on));
    set(on);
  });
  return node;
}

/** `#rrggbb`, or a position from 0 to 1 in the palette. */
function color(value: unknown, set: Set): HTMLElement {
  const box = element("div", "stage-color");
  const pick = element("input", "stage-swatch");
  pick.type = "color";
  pick.value = typeof value === "string" && /^#[0-9a-f]{6}$/iu.test(value) ? value : "#ffffff";
  const spot = number(typeof value === "number" ? value : 0, set, { min: 0, max: 1, step: 0.05 });
  spot.title = t("stage.color.palette");
  spot.setAttribute("aria-label", t("stage.color.palette"));
  const mode = (palette: boolean): void => {
    box.classList.toggle("palette", palette);
  };
  mode(typeof value === "number");
  pick.addEventListener("input", () => {
    mode(false);
    set(pick.value);
  });
  spot.addEventListener("input", () => {
    mode(true);
  });
  box.append(pick, spot);
  return box;
}

function vector(value: unknown, set: Set): HTMLElement {
  const v: number[] = Array.isArray(value) && value.length === 3 ? value.map(Number) : [0, 0, 0];
  const row = element("div", "stage-vector");
  for (const i of [0, 1, 2]) {
    row.append(
      number(v[i] ?? 0, (n) => {
        v[i] = n;
        set([...v]);
      }, { step: 0.05 }),
    );
  }
  return row;
}

const pairs = (keys: string[]): [string, string][] => keys.map((key) => [key, key]);

/** The control of `param`, with `value` in it. A value of another shape than the control shows as JSON. */
export function control(param: Param, value: unknown, set: Set, choices: Choices): HTMLElement {
  switch (param.type) {
    case "number":
    case "integer":
      return number(typeof value === "number" ? value : 0, set, {
        ...(param.min === undefined ? {} : { min: param.min }),
        ...(param.max === undefined ? {} : { max: param.max }),
        step: param.step ?? (param.type === "integer" ? 1 : 0.01),
      });
    case "bool":
      return toggle(value === true, set);
    case "enum":
      return select(pairs(param.options ?? []), String(value), set);
    case "color":
      return color(value, set);
    case "band":
      return select(pairs(choices.bands), String(value), set);
    case "event":
      return typeof value === "string" ? select(pairs(["beat", "bar", ...choices.events]), value, set) : json(value, set);
    case "light":
      return typeof value === "string" ? select([["center", "center"], ["cycle", "cycle"], ...choices.lights], value, set) : json(value, set);
    case "vector":
      return vector(value, set);
    default:
      return json(value, set);
  }
}
