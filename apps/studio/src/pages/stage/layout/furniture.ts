import type { Block, BlockKind, BlockShape, Vec3 } from "../../../core/stage.ts";
import { facingOf } from "./tv.ts";

export type Kind = BlockKind | "block";

export const KINDS: readonly Kind[] = ["block", "screen", "shelf", "chair", "sofa", "tree", "camera"];

export const kindOf = (o: Block): Kind => o.kind ?? "block";

/** The shape of a plain block. */
export type Solid = BlockShape | "box";

export const SOLIDS: readonly Solid[] = ["box", "cylinder", "sphere"];

/** What a kind of block is. A screen takes its size from `screen.ts`. */
interface Traits {
  /** The size that a click gives, in metres. */
  size: Vec3;
  color: string;
  /** The block stops light. The lit view leaves out the others. */
  solid: boolean;
  /** The block has a front. A spin turns it. */
  front: boolean;
  /** A room holds one block of this kind at most. */
  one: boolean;
}

export const DEFAULTS: Record<Kind, Traits> = {
  block: { size: [0.25, 0.25, 0.25], color: "#8b8f98", solid: true, front: false, one: false },
  screen: { size: [1.22, 0.06, 0.68], color: "#4f7cff", solid: false, front: true, one: true },
  shelf: { size: [0.8, 0.32, 1.8], color: "#a07850", solid: true, front: true, one: false },
  chair: { size: [0.45, 0.5, 0.9], color: "#8b6f55", solid: true, front: true, one: false },
  sofa: { size: [2, 0.9, 0.85], color: "#6f7a8c", solid: true, front: true, one: false },
  tree: { size: [0.8, 0.8, 2], color: "#4f8a4b", solid: true, front: false, one: false },
  camera: { size: [0.12, 0.12, 0.1], color: "#2b2d33", solid: false, front: false, one: false },
};

export const solid = (o: Block): boolean => DEFAULTS[kindOf(o)].solid;

export const single = (kind: Kind): boolean => DEFAULTS[kind].one;

export const LEVELS = 4;

export const hasFront = (o: Block): boolean => DEFAULTS[kindOf(o)].front;

export interface Part {
  position: Vec3;
  size: Vec3;
  color: string;
  /** The cylinder or the ellipsoid that fills the box. */
  shape?: BlockShape;
  /** The wall thickness of a hollow cylinder, in metres. */
  wall?: number;
}

/** `a` along `x`, `d` along `y`, in the frame of the piece of furniture. */
interface Piece {
  box: [a0: number, a1: number, d0: number, d1: number, z0: number, z1: number];
  color?: string;
}

/** `a` runs along the front, `d` from the back to the front. */
type Local = [a0: number, a1: number, d0: number, d1: number, z0: number, z1: number, color?: string];

function shelf(w: number, d: number, h: number, levels: number): Local[] {
  const side = Math.min(0.02, w / 8);
  const back = Math.min(0.012, d / 6);
  const board = Math.min(0.025, h / (3 * (levels + 1)));
  const boards = Array.from({ length: levels + 1 }, (_, k): Local => {
    const z = (k * (h - board)) / levels;
    return [side, w - side, back, d, z, z + board];
  });
  return [[0, side, 0, d, 0, h], [w - side, w, 0, d, 0, h], [side, w - side, 0, back, 0, h], ...boards];
}

function chair(w: number, d: number, h: number): Local[] {
  const seat = Math.min(0.46, h * 0.5);
  const thick = Math.min(0.04, seat / 4);
  const leg = Math.min(0.04, w / 5, d / 5);
  const back = Math.min(0.05, d / 5);
  const under = seat - thick;
  return [
    [0, leg, 0, leg, 0, under],
    [w - leg, w, 0, leg, 0, under],
    [0, leg, d - leg, d, 0, under],
    [w - leg, w, d - leg, d, 0, under],
    [0, w, 0, d, under, seat],
    [0, w, 0, back, seat, h],
  ];
}

function sofa(w: number, d: number, h: number): Local[] {
  const back = Math.min(0.22, d * 0.3);
  const arm = Math.min(0.2, w * 0.15);
  const armTop = Math.min(0.62, h * 0.75);
  const seat = Math.min(0.45, h * 0.55);
  return [
    [0, w, 0, back, 0, h],
    [0, arm, back, d, 0, armTop],
    [w - arm, w, back, d, 0, armTop],
    [arm, w - arm, back, d, 0, seat],
  ];
}

/** The boxes that draw a piece of furniture, in room space. `null` for a plain block, a screen and a camera, which draw as one box. */
export function partsOf(o: Block): Part[] | null {
  const kind = kindOf(o);
  if (kind === "screen" || kind === "camera" || (kind === "block" && !o.shape)) return null;
  if (kind === "block") return [{ position: o.position, size: o.size, color: o.color, ...(o.shape ? { shape: o.shape } : {}), ...(o.wall === undefined ? {} : { wall: o.wall }) }];
  // `limbs.ts` draws a tree.
  if (kind === "tree") return [];
  const [fx, fy] = facingOf(o);
  const along = fx === 0 ? 0 : 1;
  const [w, d, h] = along === 0 ? o.size : [o.size[1], o.size[0], o.size[2]];
  const locals = kind === "shelf" ? shelf(w, d, h, o.levels ?? LEVELS) : kind === "chair" ? chair(w, d, h) : sofa(w, d, h);
  const pieces = locals.map(([a0, a1, d0, d1, z0, z1, color]): Piece => (color === undefined ? { box: [a0, a1, d0, d1, z0, z1] } : { box: [a0, a1, d0, d1, z0, z1], color }));
  return place(o, pieces, along, fx === 0 ? fy : fx);
}

/** From the frame of the piece to room space: `along` is the axis of `a`, `sign` tells if the front looks to the positive side. */
function place(o: Block, pieces: Piece[], along: 0 | 1, sign: number): Part[] {
  const d = along === 0 ? o.size[1] : o.size[0];
  return pieces
    .filter(({ box: [a0, a1, d0, d1, z0, z1] }) => a1 > a0 && d1 > d0 && z1 > z0)
    .map(({ box: [a0, a1, d0, d1, z0, z1], color }) => {
      const [x, y, z] = o.position;
      const back = sign > 0 ? d0 : d - d1;
      const position: Vec3 = along === 0 ? [x + a0, y + back, z + z0] : [x + back, y + a0, z + z0];
      const size: Vec3 = along === 0 ? [a1 - a0, d1 - d0, z1 - z0] : [d1 - d0, a1 - a0, z1 - z0];
      return { position, size, color: color ?? o.color };
    });
}
