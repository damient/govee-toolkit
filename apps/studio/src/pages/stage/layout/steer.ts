// A drag in a camera view turns the camera in place. The room follows the pointer, as a hand that grabs it.
// The wheel changes the focal length: up zooms in.

import { type FrontAngles, frontAngles, frontVector } from "./angles.ts";
import { aimOf, fovOf, lensOf } from "./camera.ts";
import { focalOf, fovOfFocal, ratioOf } from "./lens.ts";
import { changed, checkpoint } from "./model.ts";
import { lookOf } from "./views.ts";
import { clamp } from "../../../core/math.ts";

/** The tilt stops short of straight up and down, where the turn has no meaning. */
const TILT = 89;

/** The change of focal length per pixel of wheel, as a factor. A notch of 100 px gives about 20 %. */
const WHEEL = 0.002;
/** Wheel events closer than this, in ms, make one undo step. */
const GESTURE = 400;

/** Degrees per pixel: the field of view over the height of the frame, which `space.ts` fits in the area. */
function degreesPerPixel(fov: number, ratio: number, width: number, height: number): number {
  return fov / Math.min(height, width / ratio);
}

/** The wheel changes the focal length of the camera that is shown. */
function zoomWheel(canvas: HTMLCanvasElement, signal: AbortSignal): void {
  // `fov` keeps 0.1°: the focal length of the gesture adds up the small steps of a trackpad, which a rounding would lose.
  let last = 0;
  let mm = 0;
  canvas.addEventListener(
    "wheel",
    (event) => {
      const o = lensOf(lookOf());
      if (!o) return;
      event.preventDefault();
      if (event.timeStamp - last > GESTURE) {
        checkpoint();
        mm = focalOf(o);
      }
      last = event.timeStamp;
      mm *= Math.exp(-event.deltaY * WHEEL);
      o.fov = fovOfFocal(mm, ratioOf(o));
      // At a bound of the field of view, the focal length stops too.
      mm = Math.abs(focalOf(o) - mm) > 0.5 ? focalOf(o) : mm;
      changed({ panel: false });
    },
    { signal, passive: false },
  );
}

export function steer(canvas: HTMLCanvasElement, signal: AbortSignal): void {
  let drag: { id: number; x: number; y: number; from: FrontAngles; k: number } | null = null;
  canvas.addEventListener(
    "pointerdown",
    (event) => {
      const o = lensOf(lookOf());
      if (!o || event.button !== 0) return;
      checkpoint();
      canvas.setPointerCapture(event.pointerId);
      const k = degreesPerPixel(fovOf(o), ratioOf(o), canvas.clientWidth, canvas.clientHeight);
      drag = { id: event.pointerId, x: event.clientX, y: event.clientY, from: frontAngles(aimOf(o)), k };
    },
    { signal },
  );
  canvas.addEventListener(
    "pointermove",
    (event) => {
      const o = lensOf(lookOf());
      if (!drag || !o || event.pointerId !== drag.id) return;
      const turn = drag.from.turn + (event.clientX - drag.x) * drag.k;
      const tilt = clamp(drag.from.tilt + (event.clientY - drag.y) * drag.k, [-TILT, TILT]);
      o.facing = frontVector({ turn, tilt });
      changed({ panel: false, save: false });
    },
    { signal },
  );
  const end = (event: PointerEvent): void => {
    if (!drag || event.pointerId !== drag.id) return;
    drag = null;
    changed();
  };
  zoomWheel(canvas, signal);
  canvas.addEventListener("pointerup", end, { signal });
  canvas.addEventListener("pointercancel", end, { signal });
}
