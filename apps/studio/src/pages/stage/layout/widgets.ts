import type { Vec3 } from "../../../core/stage.ts";
import { round, state } from "./model.ts";
import { KINDS, type Kind, SOLIDS, type Solid } from "./furniture.ts";
import { element } from "../../../core/dom.ts";
import { toggle } from "../../../components/switch/switch.ts";
import { t } from "../../../core/i18n.ts";

export const MAX_LEVELS = 20;

export const kindName = (kind: Kind): string => t(`stage.kind.${kind}`);

export const levelsOf = (v: number): number => Math.max(1, Math.min(MAX_LEVELS, Math.round(v)));

export function kindSelect(value: Kind, kinds: readonly Kind[], change: (kind: Kind) => void, taken = false): HTMLElement {
  const box = element("label", "stage-field wide");
  const select = element("select", "stage-input");
  for (const kind of kinds) {
    const option = new Option(kindName(kind), kind);
    // A room holds one screen at most.
    option.disabled = kind === "screen" && taken;
    select.append(option);
  }
  select.value = value;
  select.addEventListener("change", () => {
    const kind = KINDS.find((k) => k === select.value);
    if (kind) change(kind);
  });
  box.append(element("span", "stage-field-name", t("stage.kind")), select);
  return box;
}

export function shapeSelect(value: Solid, change: (shape: Solid) => void): HTMLElement {
  const box = element("label", "stage-field wide");
  const select = element("select", "stage-input");
  for (const shape of SOLIDS) select.append(new Option(t(`stage.shape.${shape}`), shape));
  select.value = value;
  select.addEventListener("change", () => {
    const shape = SOLIDS.find((s) => s === select.value);
    if (shape) change(shape);
  });
  box.append(element("span", "stage-field-name", t("stage.shape")), select);
  return box;
}

export function switchRow(name: string, on: boolean, change: (on: boolean) => void): HTMLElement {
  const line = element("label", "stage-toggle");
  line.append(element("span", "stage-field-name", name), toggle(on, change, name));
  return line;
}

export const leavesRow = (on: boolean, change: (on: boolean) => void): HTMLElement => switchRow(t("stage.tree.leaves"), on, change);

/** The wall of a tube stays below half of its thinner side, by 1 cm. */
export const wallOf = (v: number, size: Vec3): number => round(Math.max(0.005, Math.min(v, Math.min(size[0], size[1]) / 2 - 0.01)));

/** A field of `state.next` changes no layout: it makes no undo step and saves nothing. */
export function nextNumber(name: string, value: number, set: (v: number) => void, min: number, step: number): HTMLElement {
  const box = element("label", "stage-field");
  const input = element("input", "stage-input");
  Object.assign(input, { type: "number", min: String(min), step: String(step), value: String(value) });
  input.addEventListener("input", () => {
    const v = Number(input.value);
    if (input.value !== "" && Number.isFinite(v) && v >= min) set(v);
  });
  box.append(element("span", "stage-field-name", name), input);
  return box;
}

export const nextLevels = (): HTMLElement =>
  nextNumber(
    t("stage.shelf.levels"),
    state.next.levels,
    (v) => {
      state.next.levels = levelsOf(v);
    },
    1,
    1,
  );

export function row(title: string, ...fields: HTMLElement[]): HTMLElement {
  const box = element("div", "stage-row");
  box.append(element("span", "stage-row-title", title), ...fields);
  return box;
}

/** Two rows: the height of the trunk, then the width and the height of the crown. */
export function treeRows(leaves: boolean, field: (name: string, value: number, set: (v: number) => void, min: number) => HTMLElement, values: { trunk: number; width: number; crown: number }, set: (key: "trunk" | "width" | "crown", v: number) => void): HTMLElement[] {
  const one = (key: "trunk" | "width" | "crown", name: string, min: number): HTMLElement =>
    field(
      name,
      values[key],
      (v) => {
        set(key, round(v));
      },
      min,
    );
  return [row(t("stage.tree.trunk"), one("trunk", t("stage.tree.height"), 0)), row(t(leaves ? "stage.tree.crown" : "stage.tree.branches"), one("width", t("stage.tree.width"), 0.05), one("crown", t("stage.tree.height"), 0.05))];
}

