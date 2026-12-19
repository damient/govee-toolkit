import type { Block } from "../../../core/stage.ts";
import { holdAim } from "./angles.ts";
import { mainLens } from "./lens.ts";
import { changed, checkpoint, round, state } from "./model.ts";
import { trunkOf } from "./tree.ts";
import { DEFAULTS, KINDS, type Kind, LEVELS, hasFront, kindOf } from "./furniture.ts";
import { cameraFields } from "./camera.ts";
import { numberField } from "./fields.ts";
import { line } from "../../../components/line/line.ts";
import { marks } from "./marks.ts";
import { kindName, kindSelect, leavesRow, levelsOf, shapeSelect, switchRow, treeRows, wallOf } from "./widgets.ts";
import { KIND_ICONS, SOLID_ICONS } from "./tiles.ts";
import { folded } from "./fold.ts";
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

/** The shape of a plain block. A cylinder can be hollow, with a wall in metres. */
function shapeFields(o: Block): HTMLElement[] {
  const solid = o.shape ?? "box";
  const fields = [
    folded(`${o.id}:shape`, t("stage.shape"), { icon: SOLID_ICONS[solid], label: t(`stage.shape.${solid}`) }, t("stage.shape.change"), () =>
      shapeSelect(solid, (shape) => {
        checkpoint();
        if (shape === "box") delete o.shape;
        else o.shape = shape;
        if (shape !== "cylinder") delete o.wall;
        changed();
      }),
    ),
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

/** The type of a block, and the options of its type. A screen keeps its type. */
function kindPick(o: Block): HTMLElement {
  const kind = kindOf(o);
  return folded(`${o.id}:kind`, t("stage.kind"), { icon: KIND_ICONS[kind], label: kindName(kind) }, t("stage.kind.change"), () =>
    kindSelect(
      kind,
      KINDS.filter((k) => k !== "screen"),
      (next) => {
        checkpoint();
        setKind(o, next);
        changed();
      },
    ),
  );
}

export interface KindFields {
  /** The type, and the shape of a plain block with its options. */
  head: HTMLElement[];
  /** The options of the other types. */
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
    fields.push(
      leavesRow(o.leaves !== false, (on) => {
        checkpoint();
        if (on) delete o.leaves;
        else o.leaves = false;
        changed();
      }),
      ...treeRows(o.leaves !== false, (mark, value, set, min) => numberField(mark, value, set, { min }), { trunk: trunkOf(o), width: o.size[0], crown: round(o.size[2] - trunkOf(o)) }, (key, v) => {
        setTree(o, key, v);
      }),
    );
  }
  return { head, options: fields };
}
