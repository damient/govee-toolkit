import type { Placed, Vec3 } from "../../../core/stage.ts";
import { frontAngles, frontVector, fronts, lampAngles, lampVectors } from "../../../components/room-view/angles.ts";
import { orientation } from "../../../components/room-view/lamp.ts";
import { state } from "../../../components/room-view/model.ts";
import { triple } from "../../../components/room-view/fields.ts";
import type { Mark } from "../../../components/line/line.ts";
import { marks } from "../../../components/room-view/marks.ts";
import { t } from "../../../core/i18n.ts";

const LAMP_KEYS = ["turn", "tilt", "spin"] as const;
const FRONT_KEYS = ["turn", "tilt"] as const;
const TILT_STEP = 45;

const names = (keys: readonly ("turn" | "tilt" | "spin")[]): Mark[] => keys.map((k) => marks[k]());

export function lampOrientation(l: Placed): HTMLElement {
  const o = orientation(l);
  const angles = lampAngles(o.up, o.facing);
  return triple(t("stage.orientation"), names(LAMP_KEYS), LAMP_KEYS.map((k) => Math.round(angles[k] * 10) / 10), (i, v) => {
    const key = LAMP_KEYS[i];
    if (key === undefined) return;
    angles[key] = v;
    Object.assign(l, lampVectors(angles));
  }, { step: 1 });
}

export function frontOrientation(l: Placed, n: number): HTMLElement {
  const path = l.path ?? [];
  const front = fronts(path, l.facings, state.size)[n] ?? [1, 0, 0];
  const angles = frontAngles(front);
  return triple(t("stage.orientation"), names(FRONT_KEYS), FRONT_KEYS.map((k) => Math.round(angles[k] * 10) / 10), (i, v) => {
    const key = FRONT_KEYS[i];
    if (key === undefined) return;
    angles[key] = v;
    const all = fronts(path, l.facings, state.size);
    all[n] = frontVector(angles);
    l.facings = all;
  }, { step: 1 });
}

/** Every light of the chain turns 90° about the vertical, or tilts up by 45°. A tilt past straight up starts again at 45° down. */
export function turnFronts(l: Placed, vertical: boolean): void {
  const all = fronts(l.path ?? [], l.facings, state.size);
  l.facings = all.map((f): Vec3 => {
    const a = frontAngles(f);
    if (!vertical) return frontVector({ turn: a.turn + 90, tilt: a.tilt });
    return frontVector({ turn: a.turn, tilt: a.tilt >= 90 ? -TILT_STEP : a.tilt + TILT_STEP });
  });
}
