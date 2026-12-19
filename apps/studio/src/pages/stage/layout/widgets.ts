import type { Vec3 } from "../../../core/stage.ts";
import { round, state } from "./model.ts";
import { type Kind, SOLIDS, type Solid } from "./furniture.ts";
import { KIND_ICONS, SOLID_ICONS, tiles } from "./tiles.ts";
import { element } from "../../../core/dom.ts";
import { toggle } from "../../../components/switch/switch.ts";
import { type Mark, inset, line } from "../../../components/line/line.ts";
import { marks } from "./marks.ts";
import { t } from "../../../core/i18n.ts";

export const MAX_LEVELS = 20;

export const kindName = (kind: Kind): string => t(`stage.kind.${kind}`);

export const levelsOf = (v: number): number => Math.max(1, Math.min(MAX_LEVELS, Math.round(v)));

export function kindSelect(value: Kind, kinds: readonly Kind[], change: (kind: Kind) => void, taken = false): HTMLElement {
  // A room holds one screen at most.
  const items = kinds.map((kind) => ({ value: kind, label: kindName(kind), icon: KIND_ICONS[kind], disabled: kind === "screen" && taken }));
  return tiles(t("stage.kind"), items, value, change);
}

export function shapeSelect(value: Solid, change: (shape: Solid) => void): HTMLElement {
  const items = SOLIDS.map((shape) => ({ value: shape, label: t(`stage.shape.${shape}`), icon: SOLID_ICONS[shape] }));
  return tiles(t("stage.shape"), items, value, change);
}

export const switchRow = (name: string, on: boolean, change: (on: boolean) => void): HTMLElement => line(name, toggle(on, change, name));

export const leavesRow = (on: boolean, change: (on: boolean) => void): HTMLElement => switchRow(t("stage.tree.leaves"), on, change);

/** The wall of a tube stays below half of its thinner side, by 1 cm. */
export const wallOf = (v: number, size: Vec3): number => round(Math.max(0.005, Math.min(v, Math.min(size[0], size[1]) / 2 - 0.01)));

/** A field of `state.next` changes no layout: it makes no undo step and saves nothing. */
export function nextNumber(mark: Mark, value: number, set: (v: number) => void, min: number, step: number): HTMLElement {
  const input = element("input", "");
  Object.assign(input, { type: "number", min: String(min), step: String(step), value: String(value) });
  input.addEventListener("input", () => {
    const v = Number(input.value);
    if (input.value !== "" && Number.isFinite(v) && v >= min) set(v);
  });
  return inset(mark, input);
}

export const nextLevels = (): HTMLElement =>
  line(
    t("stage.shelf.levels"),
    nextNumber(
      marks.levels(),
      state.next.levels,
      (v) => {
        state.next.levels = levelsOf(v);
      },
      1,
      1,
    ),
  );

/** Two rows: the height of the trunk, then the width and the height of the crown. */
export function treeRows(leaves: boolean, field: (mark: Mark, value: number, set: (v: number) => void, min: number) => HTMLElement, values: { trunk: number; width: number; crown: number }, set: (key: "trunk" | "width" | "crown", v: number) => void): HTMLElement[] {
  const one = (key: "trunk" | "width" | "crown", mark: Mark, min: number): HTMLElement =>
    field(
      mark,
      values[key],
      (v) => {
        set(key, round(v));
      },
      min,
    );
  return [line(t("stage.tree.trunk"), one("trunk", marks.height(), 0)), line(t(leaves ? "stage.tree.crown" : "stage.tree.branches"), one("width", marks.width(), 0.05), one("crown", marks.height(), 0.05))];
}

