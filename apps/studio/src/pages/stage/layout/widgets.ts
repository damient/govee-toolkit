import type { Foliage, Leaf, Vec3 } from "../../../core/stage.ts";
import { round, state } from "./model.ts";
import { type Kind, SOLIDS, type Solid } from "./furniture.ts";
import { FOLIAGE_ICONS, KIND_ICONS, LEAF_ICONS, SOLID_ICONS, type Tile } from "./tiles.ts";
import { choice } from "./fold.ts";
import { element } from "../../../core/dom.ts";
import { toggle } from "../../../components/switch/switch.ts";
import { type Mark, inset, line } from "../../../components/line/line.ts";
import { marks } from "./marks.ts";
import { t } from "../../../core/i18n.ts";

export const MAX_LEVELS = 20;

export const kindName = (kind: Kind): string => t(`stage.kind.${kind}`);

export const levelsOf = (v: number): number => Math.max(1, Math.min(MAX_LEVELS, Math.round(v)));

/** A room holds one screen at most: `taken` turns its tile off. */
export const kindItems = (kinds: readonly Kind[], taken = false): Tile<Kind>[] => kinds.map((kind) => ({ value: kind, label: kindName(kind), icon: KIND_ICONS[kind], disabled: kind === "screen" && taken }));

export const solidItems = (): Tile<Solid>[] => SOLIDS.map((shape) => ({ value: shape, label: t(`stage.shape.${shape}`), icon: SOLID_ICONS[shape] }));

export const switchRow = (name: string, on: boolean, change: (on: boolean) => void): HTMLElement => line(name, toggle(on, change, name));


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

const FOLIAGES: readonly Foliage[] = ["round", "cone", "cylinder", "box"];
const LEAVES: readonly Leaf[] = ["broad", "needle"];

export interface TreeValues {
  leaves: boolean;
  foliage: Foliage;
  leaf: Leaf;
  trunk: number;
  width: number;
  crown: number;
}

export interface TreeChanges {
  leaves: (on: boolean) => void;
  foliage: (shape: Foliage) => void;
  leaf: (leaf: Leaf) => void;
  size: (key: "trunk" | "width" | "crown", v: number) => void;
}

/**
 * The height of the trunk, the width and height of the crown, its shape and its type, then the leaves switch.
 * Bare branches follow the shape too. With `key`, the shape and the type show folded.
 */
export function treeFields(values: TreeValues, field: (mark: Mark, value: number, set: (v: number) => void, min: number) => HTMLElement, change: TreeChanges, key?: string): HTMLElement[] {
  const one = (name: "trunk" | "width" | "crown", mark: Mark, min: number): HTMLElement =>
    field(
      mark,
      values[name],
      (v) => {
        change.size(name, round(v));
      },
      min,
    );
  const shape = choice({
    title: t("stage.tree.shape"),
    items: FOLIAGES.map((value) => ({ value, label: t(`stage.tree.shape.${value}`), icon: FOLIAGE_ICONS[value] })),
    value: values.foliage,
    change: change.foliage,
    edit: t("stage.tree.shape.change"),
    ...(key === undefined ? {} : { key: `${key}:foliage` }),
  });
  const leaf = choice({
    title: t("stage.tree.leaf"),
    items: LEAVES.map((value) => ({ value, label: t(`stage.tree.leaf.${value}`), icon: LEAF_ICONS[value] })),
    value: values.leaf,
    change: change.leaf,
    edit: t("stage.tree.leaf.change"),
    ...(key === undefined ? {} : { key: `${key}:leaf` }),
  });
  return [
    line(t("stage.tree.trunk"), one("trunk", marks.height(), 0)),
    line(t(values.leaves ? "stage.tree.crown" : "stage.tree.branches"), one("width", marks.width(), 0.05), one("crown", marks.height(), 0.05)),
    shape,
    leaf,
    switchRow(t("stage.tree.leaves"), values.leaves, change.leaves),
  ];
}
