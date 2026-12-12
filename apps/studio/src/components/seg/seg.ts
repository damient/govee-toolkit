import "./seg.css";
import { element } from "../../core/dom.ts";

export interface Choice<V extends string> {
  value: V;
  label: string;
}

export interface SegSpec<V extends string> {
  /** The name of the group, for a screen reader. */
  label: string;
  choices: readonly Choice<V>[];
  value: V;
  change: (value: V) => void;
  /** A click on the choice that is checked picks this value. */
  again?: V;
}

export interface Seg<V extends string> {
  node: HTMLElement;
  /** Checks `value` and calls no `change`. */
  set: (value: V, focus?: boolean) => void;
}

let count = 0;

/** One radio in `group` and one option in `select` for each choice. */
function fill<V extends string>(choices: readonly Choice<V>[], group: HTMLElement, select: HTMLSelectElement): HTMLInputElement[] {
  const name = `seg-${String((count += 1))}`;
  return choices.map((choice) => {
    const label = element("label", "");
    const input = element("input", "");
    input.type = "radio";
    input.name = name;
    input.value = choice.value;
    label.append(input, choice.label);
    group.append(label);
    select.add(new Option(choice.label, choice.value));
    return input;
  });
}

/** A row of segments, and a select in its place on a phone. */
export function seg<V extends string>(spec: SegSpec<V>): Seg<V> {
  const node = element("div", "seg-pick");
  const group = element("div", "seg");
  group.setAttribute("role", "radiogroup");
  group.setAttribute("aria-label", spec.label);
  const select = element("select", "seg-select");
  select.setAttribute("aria-label", spec.label);
  const inputs = fill(spec.choices, group, select);
  let current = spec.value;
  const set = (value: V, focus = false): void => {
    current = value;
    select.value = value;
    for (const input of inputs) {
      input.checked = input.value === value;
      if (input.checked && focus) input.focus();
    }
  };
  const pick = (value: V): void => {
    if (value === current) return;
    set(value);
    spec.change(value);
  };
  inputs.forEach((input, index) => {
    const value = spec.choices[index]?.value;
    if (value === undefined) return;
    // A click on the radio that is checked fires no `change`.
    input.addEventListener("click", () => {
      pick(value === current && spec.again !== undefined ? spec.again : value);
    });
    input.addEventListener("change", () => {
      pick(value);
    });
  });
  select.addEventListener("change", () => {
    const choice = spec.choices.find((item) => item.value === select.value);
    if (choice) pick(choice.value);
  });
  set(spec.value);
  node.append(group, select);
  return { node, set };
}
