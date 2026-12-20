// A drag on the chevron of a flood light or of a lamp aims it. The pointer, on the level of the light, sets the turn about
// the vertical. Shift tilts it instead. Alt turns the snap off. The spin of a lamp does not change.

import type { Placed, Vec3 } from "../../../core/stage.ts";
import { type Pt, changed, checkpoint, state } from "./model.ts";
import { frontAngles, frontVector, fronts, lampAngles, lampVectors } from "./angles.ts";
import { base, orientation } from "./lamp.ts";
import { centerOf } from "./flood.ts";
import { unproject } from "./iso.ts";
import { clamp } from "../../../core/math.ts";

/** The snap of an angle, in degrees. */
const STEP = 15;
/** Degrees of tilt per pixel of a Shift drag. */
const TILT = 0.5;

export interface Aim {
  target: Placed;
  /** The light of a chain. A lamp has 0. */
  index: number;
  start: Pt;
  /** The fronts of a chain, or the `up` and `facing` of a lamp. */
  origin: Vec3[];
  dirty: boolean;
}

export function aim(target: Placed, index: number, start: Pt): Aim {
  const o = orientation(target);
  const origin = target.path ? fronts(target.path, target.facings, state.size) : [o.up, o.facing];
  return { target, index, start, origin, dirty: false };
}

const snapAngle = (a: number, free: boolean): number => (free ? Math.round(a * 10) / 10 : Math.round(a / STEP) * STEP);

/** The direction of `s` from `center` on the floor, in degrees, or `null` too near the center. */
function azimuth(s: Pt, center: Vec3): number | null {
  const [x, y] = unproject(s[0], s[1], center[2], state.view);
  if (Math.hypot(x - center[0], y - center[1]) < 0.02) return null;
  return (Math.atan2(y - center[1], x - center[0]) * 180) / Math.PI;
}

function aimLamp(d: Aim, s: Pt, event: PointerEvent): boolean {
  const [up, facing] = d.origin;
  if (!up || !facing) return false;
  const angles = lampAngles(up, facing);
  if (event.shiftKey) {
    angles.tilt = clamp(snapAngle(angles.tilt + (d.start[1] - s[1]) * TILT, event.altKey), [0, 180]);
  } else {
    const center = base(d.target, up);
    const [now, then] = [azimuth(s, center), azimuth(d.start, center)];
    if (now === null || then === null) return false;
    angles.turn = snapAngle(angles.turn + now - then, event.altKey);
  }
  Object.assign(d.target, lampVectors(angles));
  return true;
}

function aimFront(d: Aim, s: Pt, event: PointerEvent): boolean {
  const joint = d.target.path?.[d.index];
  const was = d.origin[d.index];
  if (!joint || !was) return false;
  const angles = frontAngles(was);
  if (event.shiftKey) {
    angles.tilt = clamp(snapAngle(angles.tilt + (d.start[1] - s[1]) * TILT, event.altKey), [-90, 90]);
  } else {
    const turn = azimuth(s, centerOf(joint));
    if (turn === null) return false;
    angles.turn = snapAngle(turn, event.altKey);
  }
  d.target.facings = d.origin.map((f, i) => (i === d.index ? frontVector(angles) : f));
  return true;
}

/** The first move takes the undo step, before the light changes. */
export function aimTo(d: Aim, s: Pt, event: PointerEvent): void {
  if (!d.dirty) {
    checkpoint();
    d.dirty = true;
  }
  if (d.target.path ? aimFront(d, s, event) : aimLamp(d, s, event)) changed({ save: false });
}
