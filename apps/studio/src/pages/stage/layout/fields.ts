import { element } from "../../../core/dom.ts";
import { type Mark, inset, line } from "../../../components/line/line.ts";
import { checkpoint, changed, round } from "./model.ts";

export interface NumberSpec {
  min?: number;
  step?: number;
}

/** A number input that gives `set` each value that is a number at or above `spec.min`. */
export function numberInput(value: number, set: (v: number) => void, spec: NumberSpec = {}): HTMLInputElement {
  const input = element("input", "");
  input.type = "number";
  input.step = String(spec.step ?? 0.05);
  if (spec.min !== undefined) input.min = String(spec.min);
  input.value = String(value);
  input.addEventListener("input", () => {
    const v = Number(input.value);
    if (input.value !== "" && Number.isFinite(v) && (spec.min === undefined || v >= spec.min)) set(v);
  });
  return input;
}

/** A number field with `mark` inside it. A focus makes one undo step, each input redraws. */
export function numberField(mark: Mark, value: number, set: (v: number) => void, spec: NumberSpec = {}): HTMLElement {
  const input = numberInput(
    value,
    (v) => {
      set(round(v));
      changed({ panel: false });
    },
    spec,
  );
  input.addEventListener("focus", () => {
    checkpoint();
  });
  return inset(mark, input);
}

/** One line of number fields, one per mark. */
export function triple(title: string, marks: readonly Mark[], values: number[], set: (i: number, v: number) => void, spec: NumberSpec = {}): HTMLElement {
  return line(
    title,
    ...marks.map((mark, i) =>
      numberField(
        mark,
        values[i] ?? 0,
        (v) => {
          set(i, v);
        },
        spec,
      ),
    ),
  );
}

export function textField(name: string, value: string, type: "text" | "color", set: (v: string) => void): HTMLElement {
  const input = element("input", "stage-input");
  input.type = type;
  input.value = value;
  input.setAttribute("aria-label", name);
  input.addEventListener("focus", () => {
    checkpoint();
  });
  input.addEventListener("input", () => {
    set(input.value);
    changed({ panel: false });
  });
  return line(name, input);
}
