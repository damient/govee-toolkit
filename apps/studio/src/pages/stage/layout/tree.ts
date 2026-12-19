import type { Block, BlockShape } from "../../../core/stage.ts";
import { round } from "./model.ts";

const TRUNK = "#7a5a3a";
/** The share of the height that the trunk takes when the block gives none. */
const TRUNK_SHARE = 0.35;
/** The share of the crown that the trunk of a tree with leaves goes up into: the leaves hide its top. */
const REACH = 0.6;

/** `a` along `x`, `d` along `y`. `shape` draws the piece as the cylinder or the ellipsoid that fills its box. */
export interface Piece {
  box: [a0: number, a1: number, d0: number, d1: number, z0: number, z1: number];
  color?: string;
  shape?: BlockShape;
}

/** The height of the trunk under the crown, in metres. */
export const trunkOf = (o: Block): number => Math.min(o.size[2], o.trunk ?? round(o.size[2] * TRUNK_SHARE));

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

/** With leaves: the trunk alone, and `foliage.ts` fills the crown of the 3D view. Without: the trunk and four branches. */
export function tree(o: Block): Piece[] {
  const [w, d, h] = o.size;
  const base = trunkOf(o);
  const c = h - base;
  const trunk = Math.min(0.14, w * 0.15, d * 0.15);
  const stem = (top: number): Piece => ({ box: [w / 2 - trunk / 2, w / 2 + trunk / 2, d / 2 - trunk / 2, d / 2 + trunk / 2, 0, top], color: TRUNK, shape: "cylinder" });
  if (o.leaves !== false) return [stem(base + c * REACH)];
  return [stem(base + c * 0.7), ...branches(w, d, base, c, trunk)];
}
