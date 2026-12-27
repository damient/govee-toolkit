import type { Block } from "../../../core/stage.ts";
import { holdAim } from "../../../components/room-view/angles.ts";
import { mainLens } from "../../../components/room-view/lens.ts";
import { changed, checkpoint, round, state } from "../../../components/room-view/model.ts";
import { trunkOf } from "../../../components/room-view/tree.ts";
import { DEFAULTS, KINDS, type Kind, LEVELS, hasFront, kindOf } from "../../../components/room-view/furniture.ts";
import { cameraFields } from "../../../components/room-view/camera.ts";
import { numberField } from "../../../components/room-view/fields.ts";
import { line } from "../../../components/line/line.ts";
import { marks } from "../../../components/room-view/marks.ts";
import { kindItems, levelsOf, solidItems, switchRow, treeFields, wallOf } from "../../../components/room-view/widgets.ts";
import { choice } from "../../../components/room-view/fold.ts";
import { t } from "../../../core/i18n.ts";

/** The width keeps the middle of the tree in place. The trunk and the crown stack up to the height. */
function setTree(o: Block, key: "trunk" | "width" | "crown", v: number): void {
  const [trunk, crown] = [trunkOf(o), o.size[2] - trunkOf(o)];
  if (key === "width") {
    const [x, y] = [o.position[0] + o.size[0] / 2, o.position[1] + o.size[1] / 2];
    o.position = [round(Math.max(0, x - v / 2)), round(Math.max(0, y - v / 2)), o.position[2]];
    o.size = [v, v, o.size[2]];
    return;
  }
  o.trunk = key === "trunk" ? v : round(trunk);
  o.size = [o.size[0], o.size[1], round(key === "trunk" ? v + crown : trunk + v)];
}

function setKind(o: Block, kind: Kind): void {
  if (kind === "block") delete o.kind;
  else o.kind = kind;
  if (kind === "shelf") o.levels ??= LEVELS;
  else delete o.levels;
  if (kind !== "block") {
    delete o.shape;
    delete o.wall;
  }
  if (kind !== "tree") {
    delete o.leaves;
    delete o.foliage;
    delete o.leaf;
    delete o.trunk;
  }
  if (kind === "camera") {
    o.size = [...DEFAULTS.camera.size];
    holdAim(o, state.size);
    mainLens(o);
  } else {
    delete o.fov;
    delete o.portrait;
  }
  if (!hasFront(o) && kind !== "camera") delete o.facing;
}

function shapeFields(o: Block): HTMLElement[] {
  const solid = o.shape ?? "box";
  const fields = [
    choice({
      key: `${o.id}:shape`,
      title: t("stage.shape"),
      items: solidItems(),
      value: solid,
      edit: t("stage.shape.change"),
      change: (shape) => {
        checkpoint();
        if (shape === "box") delete o.shape;
        else o.shape = shape;
        if (shape !== "cylinder") delete o.wall;
        changed();
      },
    }),
  ];
  if (o.shape !== "cylinder") return fields;
  fields.push(
    switchRow(t("stage.shape.hollow"), o.wall !== undefined, (on) => {
      checkpoint();
      if (on) o.wall = wallOf(state.next.wall, o.size);
      else delete o.wall;
      changed();
    }),
  );
  if (o.wall !== undefined) {
    fields.push(
      line(
        t("stage.shape.wall"),
        numberField(
          marks.wall(),
          o.wall,
          (v) => {
            o.wall = wallOf(v, o.size);
          },
          { min: 0.005, step: 0.005 },
        ),
      ),
    );
  }
  return fields;
}

/** A screen keeps its type. */
function kindPick(o: Block): HTMLElement {
  const kind = kindOf(o);
  return choice({
    key: `${o.id}:kind`,
    title: t("stage.kind"),
    items: kindItems(KINDS.filter((k) => k !== "screen")),
    value: kind,
    edit: t("stage.kind.change"),
    change: (next) => {
      checkpoint();
      setKind(o, next);
      changed();
    },
  });
}

export interface KindFields {
  head: HTMLElement[];
  options: HTMLElement[];
}

export function kindFields(o: Block): KindFields {
  const head = [kindPick(o), ...(o.kind === undefined ? shapeFields(o) : [])];
  const fields: HTMLElement[] = [];
  if (o.kind === "camera") fields.push(...cameraFields(o));
  if (o.kind === "shelf") {
    fields.push(
      line(
        t("stage.shelf.levels"),
        numberField(
          marks.levels(),
          o.levels ?? LEVELS,
          (v) => {
            o.levels = levelsOf(v);
          },
          { min: 1, step: 1 },
        ),
      ),
    );
  }
  if (o.kind === "tree") {
    const values = { leaves: o.leaves !== false, foliage: o.foliage ?? "round", leaf: o.leaf ?? "broad", trunk: trunkOf(o), width: o.size[0], crown: round(o.size[2] - trunkOf(o)) } as const;
    fields.push(
      ...treeFields(values, (mark, value, set, min) => numberField(mark, value, set, { min }), {
        leaves: (on) => {
          checkpoint();
          if (on) delete o.leaves;
          else o.leaves = false;
          changed();
        },
        foliage: (shape) => {
          checkpoint();
          if (shape === "round") delete o.foliage;
          else o.foliage = shape;
          changed();
        },
        leaf: (leaf) => {
          checkpoint();
          if (leaf === "broad") delete o.leaf;
          else o.leaf = leaf;
          changed();
        },
        size: (key, v) => {
          setTree(o, key, v);
        },
      }, o.id),
    );
  }
  return { head, options: fields };
}
