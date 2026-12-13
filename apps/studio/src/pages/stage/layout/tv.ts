import type { Block } from "../../../core/stage.ts";
import { rotate } from "./iso.ts";
import { state } from "./model.ts";

export const BODY = "#202227";

/** The side of the box in view space that holds the front: `u1` and `v1` face the viewer, `u0` and `v0` face away. */
export type Side = "u0" | "u1" | "v0" | "v1";

/** `x` then `y`. With no `facing`, a screen faces the room center across its thinner side, as on the server. */
export function facingOf(o: Block): [number, number] {
  const [fx, fy] = o.facing ?? [0, 0];
  if (Math.abs(fx) > Math.abs(fy)) return [Math.sign(fx), 0];
  if (Math.abs(fy) > 0) return [0, Math.sign(fy)];
  const axis = o.size[0] >= o.size[1] ? 1 : 0;
  const center = (o.position[axis] ?? 0) + (o.size[axis] ?? 0) / 2;
  const sign = (state.size[axis] ?? 0) / 2 >= center ? 1 : -1;
  return axis === 0 ? [sign, 0] : [0, sign];
}

export function turnFacing(o: Block): void {
  const [fx, fy] = facingOf(o);
  o.facing = [-fy, fx, 0];
}

export function frontOf(o: Block): Side | null {
  if (o.kind !== "screen") return null;
  const [du, dv] = rotate(...facingOf(o), state.view.rot);
  if (Math.abs(du) > Math.abs(dv)) return du > 0 ? "u1" : "u0";
  return dv > 0 ? "v1" : "v0";
}
