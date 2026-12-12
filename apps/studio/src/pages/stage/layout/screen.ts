// The screen of the room: the block that DreamView maps the image onto.

import type { Block } from "../../../core/stage.ts";
import { changed, checkpoint, newId, round, select, state } from "./model.ts";
import { facingOf } from "./tv.ts";
import { numberField } from "./fields.ts";
import { button } from "../../../components/button/button.ts";
import { element } from "../../../core/dom.ts";
import { help } from "../../../components/help/help.ts";
import { t } from "../../../core/i18n.ts";

const COLOR = "#4f7cff";
const INCH = 0.0254;
/** The depth of a screen, in metres. It is fixed. */
const DEPTH = 0.06;
const RATIOS = [
  ["16:9", 16 / 9],
  ["21:9", 64 / 27],
  ["32:9", 32 / 9],
  ["16:10", 16 / 10],
  ["4:3", 4 / 3],
] as const;

/** Width and height in metres of a screen of `inches` on the diagonal. */
function sizeOf(inches: number, ratio: number): [number, number] {
  const height = (inches * INCH) / Math.hypot(ratio, 1);
  return [round(height * ratio), round(height)];
}

/** The axis of the width of a screen on the floor. */
const alongOf = (o: Block): 0 | 1 => (facingOf(o)[0] === 0 ? 0 : 1);

const diagonalOf = (o: Block): number => Math.round(Math.hypot(o.size[alongOf(o)], o.size[2]) / INCH);

/** The ratio of the list that is nearest to the ratio of the screen. */
function ratioOf(o: Block): number {
  const actual = o.size[alongOf(o)] / Math.max(o.size[2], 0.01);
  const [, nearest] = RATIOS.reduce((best, next) => (Math.abs(next[1] - actual) < Math.abs(best[1] - actual) ? next : best));
  return nearest;
}

/** Give the screen a new size. Its center stays in place. */
function resize(o: Block, inches: number, ratio: number): void {
  const along = alongOf(o);
  const [width, height] = sizeOf(inches, ratio);
  o.position[along] = round(Math.max(0, o.position[along] + (o.size[along] - width) / 2));
  o.position[2] = round(Math.max(0, o.position[2] + (o.size[2] - height) / 2));
  o.size[along] = width;
  o.size[2] = height;
}

/** The diagonal in inches and the ratio of a screen. Its depth is fixed. */
export function screenSize(o: Block): HTMLElement {
  const row = element("div", "stage-row");
  const diagonal = numberField(
    t("stage.screen.diagonal"),
    diagonalOf(o),
    (inches) => {
      resize(o, Math.max(10, Math.round(inches)), ratioOf(o));
    },
    { min: 10, step: 1 },
  );
  const box = element("label", "stage-field");
  const ratio = element("select", "stage-input");
  for (const [name, value] of RATIOS) ratio.append(new Option(name, String(value)));
  ratio.value = String(ratioOf(o));
  ratio.addEventListener("change", () => {
    checkpoint();
    resize(o, diagonalOf(o), Number(ratio.value));
    changed();
  });
  box.append(element("span", "stage-field-name", t("stage.screen.ratio")), ratio);
  row.append(diagonal, box);
  return row;
}

export const isScreen = (block: Block): boolean => block.kind === "screen";

/** A new screen of 55 inches in 16:9 stands at the middle of the wall at `y` = 0, its center 1.2 m up, and faces the room. */
function addScreen(): void {
  checkpoint();
  const [width, height] = sizeOf(55, 16 / 9);
  const x = round(Math.max(0, (state.size[0] - width) / 2));
  const z = round(Math.max(0, Math.min(1.2, state.size[2] / 2) - height / 2));
  const id = newId("screen");
  const size: [number, number, number] = [width, DEPTH, height];
  state.objects.push({ id, label: t("stage.screen"), color: COLOR, position: [x, 0, z], size, kind: "screen", facing: [0, 1, 0] });
  select({ kind: "object", id });
  changed();
}

/** The section of the screen: Add a screen, or a button that selects it. */
export function screenSection(): HTMLElement {
  const screen = state.objects.find((block) => isScreen(block));
  const head = element("h2", "stage-section-title", t("stage.screen"));
  head.append(help(t("stage.screen.help")));
  const action = button(t(screen ? "stage.screen.edit" : "stage.screen.add"));
  action.addEventListener("click", () => {
    if (screen) select({ kind: "object", id: screen.id });
    else addScreen();
  });
  const section = element("section", "stage-section");
  section.append(head, action);
  return section;
}
