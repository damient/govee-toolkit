import type { Block, Foliage, Vec3 } from "../../../core/stage.ts";
import { round } from "./model.ts";

export const BARK = "#7a5a3a";
/** The share of the height that the trunk takes when the block gives none. */
const TRUNK_SHARE = 0.35;
/** The radius at the end of a limb, as a share of the radius at its start. Each limb starts at the end radius of its parent. */
export const TAPER = 0.6;
/** The thinnest limb, in metres. */
const TWIG = 0.004;
/** The main branches of one tree. */
const MAIN = 7;

/** A tapered limb from `from` to `to`, in room space. `radius` is in metres at `from`. */
export interface Limb {
  from: Vec3;
  to: Vec3;
  radius: number;
}

/** The height of the trunk under the crown, in metres. */
export const trunkOf = (o: Block): number => Math.min(o.size[2], o.trunk ?? round(o.size[2] * TRUNK_SHARE));

/** The half width of the crown at `f`, from 0 at its base to 1 at its top, as a share of the half side. */
function radiusAt(shape: Foliage, f: number): number {
  if (shape === "cone") return 1 - f;
  if (shape === "round") return Math.sqrt(Math.max(0, 1 - (2 * f - 1) ** 2));
  return 1;
}

/** The highest point of the crown at or above `from`, as a share of its height, that is still `q` wide or wider. */
function topAt(shape: Foliage, q: number, from: number): number {
  let f = 1;
  while (f > from && radiusAt(shape, f) < q) f -= 0.01;
  return f;
}

const thick = (r: number): number => Math.max(TWIG, r);

/** The same tree grows the same limbs at each build. */
function seeded(id: string): () => number {
  let s = 2_166_136_261;
  for (const ch of id) s = Math.imul(s ^ (ch.codePointAt(0) ?? 0), 16_777_619) >>> 0;
  return () => {
    s = (s * 1_664_525 + 1_013_904_223) % 4_294_967_296;
    return s / 4_294_967_296;
  };
}

/**
 * The trunk, a leader to the top, and main branches that climb around the trunk. Each main branch bends up and forks.
 * The tips reach the crown shape of `foliage`. With leaves, they stay inside the leaves.
 */
export function limbs(o: Block): Limb[] {
  const next = seeded(o.id);
  const [w, d, h] = o.size;
  const [x, y, z] = o.position;
  const base = trunkOf(o);
  const c = h - base;
  const shape = o.foliage ?? "round";
  const inside = o.leaves === false ? 0.95 : 0.8;
  // About 5 cm for a tree of 2 m, and 13 cm for 7.5 m.
  const trunk = Math.min(0.02 + 0.015 * h, w * 0.08, d * 0.08);
  const top = base + c * 0.75;
  const at = (q: number, turn: number, f: number): Vec3 => [x + w / 2 + Math.cos(turn) * q * (w / 2), y + d / 2 + Math.sin(turn) * q * (d / 2), z + base + c * f];
  const foot = at(0, 0, 0);
  const out: Limb[] = [
    { from: [foot[0], foot[1], z], to: [foot[0], foot[1], z + top], radius: thick(trunk) },
    { from: [foot[0], foot[1], z + top], to: at(0, 0, 0.95), radius: thick(trunk * TAPER) },
  ];
  if (c <= 0) return out.slice(0, 1);
  for (let i = 0; i < MAIN; i += 1) {
    const f = 0.05 + (0.6 * i) / (MAIN - 1) + next() * 0.04;
    const turn = i * 2.4 + next() * 0.5;
    const root = thick(trunk * (1 - ((1 - TAPER) * (base + c * f)) / top) * 0.55);
    const fe = Math.min(0.95, f + 0.15 + next() * 0.15);
    const qe = radiusAt(shape, fe) * inside * (0.8 + next() * 0.2);
    const [mf, mq] = [f + (fe - f) * 0.35, qe * 0.55];
    const mid = at(mq, turn, mf);
    out.push({ from: at(0, turn, f), to: mid, radius: root }, { from: mid, to: at(qe, turn, fe), radius: thick(root * TAPER) });
    for (const side of [-1, 1]) {
      const bend = turn + side * (0.5 + next() * 0.3);
      const want = mq * 1.1;
      const ft = Math.min(Math.min(0.97, mf + 0.1 + next() * 0.15), topAt(shape, want / inside, mf));
      const qt = Math.max(want, radiusAt(shape, ft) * inside * (0.75 + next() * 0.2));
      out.push({ from: mid, to: at(qt, bend, ft), radius: thick(root * TAPER * TAPER) });
    }
  }
  return out;
}
