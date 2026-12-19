import type { Block } from "../../../core/stage.ts";
import { changed, checkpoint, round, state } from "./model.ts";
import { facingOf } from "./tv.ts";
import { numberField } from "./fields.ts";
import { line } from "../../../components/line/line.ts";
import { marks } from "./marks.ts";
import { element } from "../../../core/dom.ts";
import { t } from "../../../core/i18n.ts";

const INCH = 0.0254;
/** In metres. */
const DEPTH = 0.06;
const RATIOS = [
  ["16:9", 16 / 9],
  ["21:9", 64 / 27],
  ["32:9", 32 / 9],
  ["16:10", 16 / 10],
  ["4:3", 4 / 3],
] as const;

/** In metres. `inches` is the diagonal. */
function sizeOf(inches: number, ratio: number): [number, number] {
  const height = (inches * INCH) / Math.hypot(ratio, 1);
  return [round(height * ratio), round(height)];
}

const alongOf = (o: Block): 0 | 1 => (facingOf(o)[0] === 0 ? 0 : 1);

const diagonalOf = (o: Block): number => Math.round(Math.hypot(o.size[alongOf(o)], o.size[2]) / INCH);

function ratioOf(o: Block): number {
  const actual = o.size[alongOf(o)] / Math.max(o.size[2], 0.01);
  const [, nearest] = RATIOS.reduce((best, next) => (Math.abs(next[1] - actual) < Math.abs(best[1] - actual) ? next : best));
  return nearest;
}

/** Its center stays in place. */
function resize(o: Block, inches: number, ratio: number): void {
  const along = alongOf(o);
  const [width, height] = sizeOf(inches, ratio);
  o.position[along] = round(Math.max(0, o.position[along] + (o.size[along] - width) / 2));
  o.position[2] = round(Math.max(0, o.position[2] + (o.size[2] - height) / 2));
  o.size[along] = width;
  o.size[2] = height;
}

export function screenSize(o: Block): HTMLElement[] {
  const diagonal = numberField(
    marks.diagonal(),
    diagonalOf(o),
    (inches) => {
      resize(o, Math.max(10, Math.round(inches)), ratioOf(o));
    },
    { min: 10, step: 1 },
  );
  const ratio = element("select", "stage-input");
  ratio.setAttribute("aria-label", t("stage.screen.ratio"));
  for (const [name, value] of RATIOS) ratio.append(new Option(name, String(value)));
  ratio.value = String(ratioOf(o));
  ratio.addEventListener("change", () => {
    checkpoint();
    resize(o, diagonalOf(o), Number(ratio.value));
    changed();
  });
  return [line(t("stage.screen.diagonal"), diagonal), line(t("stage.screen.ratio"), ratio)];
}

export const isScreen = (block: Block): boolean => block.kind === "screen";

/** Across a drawn footprint: the width runs along its longer side, the height follows 16:9. */
export function fitScreen(o: Block): void {
  const [along, across] = o.size[0] >= o.size[1] ? ([0, 1] as const) : ([1, 0] as const);
  const width = o.size[along];
  const height = round((width * 9) / 16);
  const middle = o.position[across] + o.size[across] / 2;
  o.size[across] = DEPTH;
  o.size[2] = height;
  o.position[across] = round(Math.max(0, middle - DEPTH / 2));
  o.position[2] = round(Math.max(0, Math.min(1.2, state.size[2] / 2) - height / 2));
}
