import type { Block, BlockShape } from "../../../core/stage.ts";
import { round } from "./model.ts";

const TRUNK = "#7a5a3a";
/** The share of the height that the trunk takes when the block gives none. */
const TRUNK_SHARE = 0.35;
/** The height of one disc of the crown and its gap, in metres: a taller crown takes more discs. */
const LAYER = 0.3;
/** The share of a layer that the gap above its disc takes. */
const GAP = 0.25;

/** `a` along `x`, `d` along `y`. `shape` draws the piece as the cylinder or the ellipsoid that fills its box. */
export interface Piece {
  box: [a0: number, a1: number, d0: number, d1: number, z0: number, z1: number];
  color?: string;
  shape?: BlockShape;
}

/** The height of the trunk under the crown, in metres. */
export const trunkOf = (o: Block): number => Math.min(o.size[2], o.trunk ?? round(o.size[2] * TRUNK_SHARE));

/** The crown is a stack of discs inside an ellipsoid of `w` by `d` by `c`. The trunk shows in the gap between two discs. */
function crown(w: number, d: number, base: number, c: number, trunk: number): Piece[] {
  if (c <= 0) return [];
  const [cw, cd] = [w / 2, d / 2];
  const count = Math.max(2, Math.round(c / LAYER));
  const step = c / count;
  const thick = step * (1 - GAP);
  const pieces: Piece[] = [];
  for (let k = 0; k < count; k += 1) {
    const z0 = base + k * step;
    // The share of the half width of the ellipsoid at the middle of the disc. A disc keeps a third of the width at least.
    const t = (z0 + thick / 2 - base - c / 2) / (c / 2);
    const share = Math.max(1 / 3, Math.sqrt(Math.max(0, 1 - t * t)));
    const [ra, rd] = [cw * share, cd * share];
    pieces.push({ box: [cw - ra, cw + ra, cd - rd, cd + rd, z0, z0 + thick], shape: "cylinder" });
    if (k < count - 1) pieces.push({ box: [cw - trunk / 2, cw + trunk / 2, cd - trunk / 2, cd + trunk / 2, z0 + thick, z0 + step], color: TRUNK, shape: "cylinder" });
  }
  return pieces;
}

/** Four bare branches between the top of the trunk and the top of the block, inside `w` by `d`. */
function branches(w: number, d: number, base: number, c: number, trunk: number): Piece[] {
  const [cw, cd] = [w / 2, d / 2];
  const bar = Math.min(0.04, trunk * 0.6);
  const twig = c * 0.3;
  const bare = (box: Piece["box"]): Piece => ({ box, color: TRUNK });
  return ([
    [1, 0, 0.1],
    [-1, 0, 0.3],
    [0, 1, 0.2],
    [0, -1, 0.4],
  ] as const).flatMap(([sa, sd, at]): Piece[] => {
    const z = base + c * at;
    const top = Math.min(base + c, z + bar + twig);
    if (sa !== 0) {
      const [near, far] = [trunk / 2, w * 0.45];
      const span = (from: number, to: number): [number, number] => (sa > 0 ? [cw + from, cw + to] : [cw - to, cw - from]);
      return [bare([...span(near, far - bar), cd - bar / 2, cd + bar / 2, z, z + bar]), bare([...span(far - bar, far), cd - bar / 2, cd + bar / 2, z, top])];
    }
    const [near, far] = [trunk / 2, d * 0.45];
    const span = (from: number, to: number): [number, number] => (sd > 0 ? [cd + from, cd + to] : [cd - to, cd - from]);
    return [bare([cw - bar / 2, cw + bar / 2, ...span(near, far - bar), z, z + bar]), bare([cw - bar / 2, cw + bar / 2, ...span(far - bar, far), z, top])];
  });
}

/** With leaves: a trunk under a stack of discs. Without: a trunk that goes up into the crown, and four branches. */
export function tree(o: Block): Piece[] {
  const [w, d, h] = o.size;
  const base = trunkOf(o);
  const c = h - base;
  const trunk = Math.min(0.14, w * 0.15, d * 0.15);
  const stem = (top: number): Piece => ({ box: [w / 2 - trunk / 2, w / 2 + trunk / 2, d / 2 - trunk / 2, d / 2 + trunk / 2, 0, top], color: TRUNK, shape: "cylinder" });
  if (o.leaves !== false) return [stem(base), ...crown(w, d, base, c, trunk)];
  return [stem(base + c * 0.7), ...branches(w, d, base, c, trunk)];
}
