import type { Block, Vec3 } from "../../../core/stage.ts";
import { holdAim } from "./angles.ts";
import { mainLens } from "./lens.ts";
import { BLOCK, type Pt, changed, round, state } from "./model.ts";
import { DEFAULTS, KINDS, single } from "./furniture.ts";
import { fitScreen, isScreen } from "./screen.ts";
import { footprint } from "./edit.ts";
import { tool } from "./keys.ts";
import { line } from "../../../components/line/line.ts";
import { marks } from "./marks.ts";
import { kindItems, kindName, nextLevels, nextNumber, solidItems, switchRow, treeFields, wallOf } from "./widgets.ts";
import { choice } from "./fold.ts";
import { iconButton } from "../../../components/button/button.ts";
import { CLOSE } from "../../../components/icon/icon.ts";
import { element } from "../../../core/dom.ts";
import { help } from "../../../components/help/help.ts";
import { t } from "../../../core/i18n.ts";

/** The height of a new camera, in metres. */
const EYE = 1.4;

/** The block that the block tool draws from `a` to `b`, as `state.next` sets it. */
export function draftOf(a: Pt, b: Pt): Block {
  const { kind, shape, levels, leaves, foliage, leaf, trunk, width, crown } = state.next;
  const base = DEFAULTS[kind];
  const size: Vec3 = kind === "tree" ? [width, width, round(trunk + crown)] : base.size;
  const draft: Block = { id: "", label: kind === "block" ? BLOCK.label : kindName(kind), color: base.color, ...footprint(a, b, size) };
  if (kind === "block") {
    if (shape !== "box") draft.shape = shape;
    if (shape === "cylinder" && state.next.hollow) draft.wall = wallOf(state.next.wall, draft.size);
    return draft;
  }
  draft.kind = kind;
  if (kind === "shelf") draft.levels = levels;
  if (kind === "tree") {
    if (!leaves) draft.leaves = false;
    if (foliage !== "round") draft.foliage = foliage;
    if (leaf !== "broad") draft.leaf = leaf;
    draft.trunk = trunk;
    // A tree is round: a drag gives the width of its longer side.
    const side = Math.max(draft.size[0], draft.size[1]);
    draft.size = [side, side, draft.size[2]];
  }
  if (kind === "screen") fitScreen(draft);
  if (kind === "camera") {
    // A camera takes its size from a click, at the height of the eyes.
    const at = footprint(a, a, base.size).position;
    draft.position = [at[0], at[1], round(Math.max(0, Math.min(EYE, state.size[2] - base.size[2])))];
    draft.size = [...base.size];
    holdAim(draft, state.size);
    mainLens(draft);
  }
  return draft;
}

/** The shape of the next plain block. A cylinder can be hollow. */
function nextBlock(): HTMLElement[] {
  const next = state.next;
  const fields = [
    choice({
      title: t("stage.shape"),
      items: solidItems(),
      value: next.shape,
      edit: t("stage.shape.change"),
      change: (shape) => {
        next.shape = shape;
        changed({ save: false });
      },
    }),
  ];
  if (next.shape !== "cylinder") return fields;
  fields.push(
    switchRow(t("stage.shape.hollow"), next.hollow, (on) => {
      next.hollow = on;
      changed({ save: false });
    }),
  );
  if (next.hollow) {
    fields.push(
      line(
        t("stage.shape.wall"),
        nextNumber(
          marks.wall(),
          next.wall,
          (v) => {
            next.wall = round(v);
          },
          0.005,
          0.005,
        ),
      ),
    );
  }
  return fields;
}

function nextTree(): HTMLElement[] {
  const next = state.next;
  return treeFields(next, (mark, value, set, min) => nextNumber(mark, value, set, min, 0.05), {
    leaves: (on) => {
      next.leaves = on;
      changed({ save: false });
    },
    foliage: (shape) => {
      next.foliage = shape;
      changed({ save: false });
    },
    leaf: (leaf) => {
      next.leaf = leaf;
      changed({ save: false });
    },
    size: (key, v) => {
      next[key] = v;
    },
  });
}

/** The type of the next block and its options, alone in the panel while the block tool is on. */
export function blocksSection(): HTMLElement {
  const head = element("h2", "stage-section-title", t("stage.blocks"));
  const action = iconButton(CLOSE, t("modal.close"));
  action.classList.add("stage-section-action");
  action.addEventListener("click", () => {
    tool("select");
  });
  head.append(help(t("stage.blocks.help")), action);
  const section = element("section", "stage-section");
  section.append(head);
  const taken = state.objects.some((o) => isScreen(o));
  if (taken && single(state.next.kind)) state.next.kind = "block";
  const pick = choice({
    title: t("stage.kind"),
    items: kindItems(KINDS, taken),
    value: state.next.kind,
    edit: t("stage.kind.change"),
    change: (kind) => {
      state.next.kind = kind;
      changed({ save: false });
    },
  });
  section.append(pick);
  if (state.next.kind === "block") section.append(...nextBlock());
  if (state.next.kind === "shelf") section.append(nextLevels());
  if (state.next.kind === "tree") section.append(...nextTree());
  return section;
}
