import { element } from "../../../core/dom.ts";
import { checkpoint, changed, round } from "./model.ts";

export interface NumberSpec {
  min?: number;
  step?: number;
}

/** A number field. A focus makes one undo step, each input redraws. */
export function numberField(name: string, value: number, set: (v: number) => void, spec: NumberSpec = {}): HTMLElement {
  const box = element("label", "stage-field");
  const input = element("input", "stage-input");
  input.type = "number";
  input.step = String(spec.step ?? 0.05);
  if (spec.min !== undefined) input.min = String(spec.min);
  input.value = String(value);
  input.addEventListener("focus", () => {
    checkpoint();
  });
  input.addEventListener("input", () => {
    const v = Number(input.value);
    if (input.value === "" || !Number.isFinite(v) || (spec.min !== undefined && v < spec.min)) return;
    set(round(v));
    changed({ panel: false });
  });
  box.append(element("span", "stage-field-name", name), input);
  return box;
}

/** Three number fields in a row, for `x y z` or `w d h`. */
export function triple(title: string, names: readonly string[], values: number[], set: (i: number, v: number) => void, spec: NumberSpec = {}): HTMLElement {
  const row = element("div", "stage-row");
  row.append(element("span", "stage-row-title", title));
  for (const [i, name] of names.entries()) {
    row.append(
      numberField(
        name,
        values[i] ?? 0,
        (v) => {
          set(i, v);
        },
        spec,
      ),
    );
  }
  return row;
}

export function textField(name: string, value: string, type: "text" | "color", set: (v: string) => void): HTMLElement {
  const box = element("label", "stage-field wide");
  const input = element("input", "stage-input");
  input.type = type;
  input.value = value;
  input.addEventListener("focus", () => {
    checkpoint();
  });
  input.addEventListener("input", () => {
    set(input.value);
    changed({ panel: false });
  });
  box.append(element("span", "stage-field-name", name), input);
  return box;
}
