import type { Block, BlockShape, Placed } from "../../../core/stage.ts";
import { type Box, box } from "./iso.ts";
import { state } from "./model.ts";

const EPS = 1e-6;

const behind = (a: Box, c: Box): boolean => a.u1 <= c.u0 + EPS || a.v1 <= c.v0 + EPS || a.z1 <= c.z0 + EPS;

export interface Item {
  b: Box;
  o?: Block;
  l?: Placed;
  part?: number | undefined;
  /** A part of a piece of furniture: its color. */
  color?: string;
  /** A part that draws as a cylinder or an ellipsoid. */
  shape?: BlockShape;
  /** The wall thickness of a hollow cylinder, in metres. */
  wall?: number;
}

/** Back to front, as indices of `items`. `behind` is exact for boxes that do not intersect. A pair that intersects, or a cycle, falls back to the depth of the center. */
export function order(items: Item[]): number[] {
  const depths = items.map(({ b }) => (state.view.flat ? (b.v0 + b.v1) / 2 : (b.u0 + b.u1 + b.v0 + b.v1) / 2 + (b.z0 + b.z1) / 4));
  const depth = (i: number): number => depths[i] ?? 0;
  const after: number[][] = items.map(() => []);
  const count = items.map(() => 0);
  const get = (i: number): Item => items[i] ?? { b: box([0, 0, 0], [0, 0, 0], 0) };
  for (let i = 0; i < items.length; i += 1) {
    for (let j = i + 1; j < items.length; j += 1) {
      const ij = behind(get(i).b, get(j).b);
      const ji = behind(get(j).b, get(i).b);
      if (ij === ji && ij) continue;
      const first = ij === ji ? (depth(i) <= depth(j) ? i : j) : ij ? i : j;
      const second = first === i ? j : i;
      after[first]?.push(second);
      count[second] = (count[second] ?? 0) + 1;
    }
  }
  const result: number[] = [];
  const done = new Set<number>();
  const ready = items.map((_, i) => i).filter((i) => count[i] === 0);
  while (result.length < items.length) {
    if (ready.length === 0) {
      const rest = items.map((_, i) => i).filter((i) => (count[i] ?? 0) > 0 && !done.has(i));
      rest.sort((a, c) => depth(a) - depth(c));
      const next = rest[0] ?? 0;
      count[next] = 0;
      ready.push(next);
    }
    ready.sort((a, c) => depth(c) - depth(a));
    const i = ready.pop() ?? 0;
    result.push(i);
    done.add(i);
    for (const k of after[i] ?? []) {
      count[k] = (count[k] ?? 1) - 1;
      if (count[k] === 0) ready.push(k);
    }
  }
  return result;
}

const same = (a: Box, b: Box): boolean => a.u0 === b.u0 && a.u1 === b.u1 && a.v0 === b.v0 && a.v1 === b.v1 && a.z0 === b.z0 && a.z1 === b.z1;

/** The last order and the boxes that it sorted: the live view draws the same boxes at each frame, and `order` is quadratic. */
let sorted: { boxes: Box[]; order: number[] } | null = null;

export function cachedOrder(items: Item[]): Item[] {
  const boxes = items.map((item) => item.b);
  const kept = sorted;
  const fresh = kept !== null && kept.boxes.length === boxes.length && boxes.every((b, i) => {
    const old = kept.boxes[i];
    return old !== undefined && same(b, old);
  });
  if (!fresh) sorted = { boxes, order: order(items) };
  return (sorted?.order ?? []).flatMap((i) => items[i] ?? []);
}
