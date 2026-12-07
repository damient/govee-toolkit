// One control per parameter type of the effect manifest.

import type { Param } from "../../../core/stage.ts";
import { TRASH } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { iconButton } from "../../../components/button/button.ts";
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

/** `unset` makes the field optional: an empty field is the unset value, and `value` `null` shows it. */
export function number(value: number | null, set: (value: number) => void, spec: { min?: number; max?: number; step?: number }, unset?: () => void): HTMLInputElement {
  const input = element("input", "stage-input");
  input.type = "number";
  if (spec.min !== undefined) input.min = String(spec.min);
  if (spec.max !== undefined) input.max = String(spec.max);
  input.step = String(spec.step ?? "any");
  input.value = value === null ? "" : String(value);
  if (unset) input.placeholder = t("stage.param.none");
  input.addEventListener("input", () => {
    const v = Number(input.value);
    if (input.value === "" && unset) unset();
    if (input.value === "" || !Number.isFinite(v)) return;
    set(v);
  });
  return input;
}

function line(value: unknown, set: Set): HTMLInputElement {
  const input = element("input", "stage-input");
  input.type = "text";
  input.spellcheck = false;
  input.value = typeof value === "string" ? value : "";
  input.addEventListener("change", () => {
    set(input.value);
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
  const optional = param.optional === true;
  const unset = (): void => {
    set(null);
  };
  // The first choice of an optional select is the unset value, `null`.
  const shown = typeof value === "string" ? value : JSON.stringify(value);
  const choose = (options: [string, string][]): HTMLSelectElement =>
    optional
      ? select([["", t("stage.param.none")], ...options], value === null ? "" : shown, (next) => {
        set(next === "" ? null : next);
      })
      : select(options, shown, set);
  const named = typeof value === "string" || (optional && value === null);
  switch (param.type) {
    case "number":
    case "integer":
      return number(typeof value === "number" ? value : optional ? null : 0, set, {
        ...(param.min === undefined ? {} : { min: param.min }),
        ...(param.max === undefined ? {} : { max: param.max }),
        step: param.step ?? (param.type === "integer" ? 1 : 0.01),
      }, optional ? unset : undefined);
    case "bool":
      return toggle(value === true, set);
    case "enum":
      return choose(pairs(param.options ?? []));
    case "color":
      return color(value, set);
    case "band":
      return choose(pairs(choices.bands));
    case "event":
      return named ? choose(pairs(["beat", "bar", ...choices.events])) : json(value, set);
    case "light":
      return named ? choose([["center", "center"], ["cycle", "cycle"], ...choices.lights]) : json(value, set);
    case "vector":
      return vector(value, set);
    case "text":
      return line(value, set);
    default:
      return json(value, set);
  }
}

/** A control under its name, on the whole width of the inspector. */
export function field(name: string, input: HTMLElement): HTMLElement {
  const box = element("label", "stage-field wide");
  box.append(element("span", "stage-field-name", name), input);
  return box;
}

/** The title of an inspector, with the button that deletes what it shows. */
export function inspectorHead(title: HTMLElement, label: string, remove: () => void): HTMLElement {
  const head = element("div", "stage-inspector-head");
  const trash = iconButton(TRASH, label);
  trash.classList.add("stage-danger");
  trash.addEventListener("click", remove);
  head.append(title, trash);
  return head;
}
