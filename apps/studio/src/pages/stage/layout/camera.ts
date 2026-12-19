import type { Block, Vec3 } from "../../../core/stage.ts";
import { defaultFront, frontAngles, frontVector, unit } from "./angles.ts";
import { project } from "./iso.ts";
import { state } from "./model.ts";
import type { Paint } from "./paint.ts";
import { numberField, triple } from "./fields.ts";
import { t } from "../../../core/i18n.ts";

export const FOV = 60;
const FOV_RANGE = [10, 150] as const;
/** The length of the lines that show the field of view in the iso view, in metres. */
const REACH = 0.45;

export const isCamera = (o: Block): boolean => o.kind === "camera";

export const centerOf = (o: Block): Vec3 => [o.position[0] + o.size[0] / 2, o.position[1] + o.size[1] / 2, o.position[2] + o.size[2] / 2];

/** A unit vector. A camera without `facing` looks at the middle of the room, level. */
export const aimOf = (o: Block): Vec3 => unit(o.facing) ?? defaultFront(centerOf(o), state.size);

export const fovOf = (o: Block): number => o.fov ?? FOV;

export const cameras = (): Block[] => state.objects.filter(isCamera);

/** The turn and the tilt of the aim, and the field of view. */
export function cameraFields(o: Block): HTMLElement[] {
  const keys = ["turn", "tilt"] as const;
  const angles = frontAngles(aimOf(o));
  return [
    triple(t("stage.camera.aim"), [t("stage.angle.turn"), t("stage.angle.tilt")], keys.map((k) => angles[k]), (i, v) => {
      const key = keys[i];
      if (key === undefined) return;
      angles[key] = v;
      o.facing = frontVector(angles);
    }, { step: 1 }),
    numberField(t("stage.camera.fov"), fovOf(o), (v) => {
      o.fov = Math.max(FOV_RANGE[0], Math.min(FOV_RANGE[1], v));
    }, { min: FOV_RANGE[0], step: 1 }),
  ];
}

/** The four corners of the field of view at `reach` metres, as a 4:3 frame. */
export function frustum(o: Block, reach: number): Vec3[] {
  const f = aimOf(o);
  const side = unit([f[1], -f[0], 0]) ?? [1, 0, 0];
  const up: Vec3 = [side[1] * f[2] - side[2] * f[1], side[2] * f[0] - side[0] * f[2], side[0] * f[1] - side[1] * f[0]];
  const h = Math.tan((fovOf(o) * Math.PI) / 360) * reach;
  const w = (h * 4) / 3;
  const c = centerOf(o);
  const at = (k: 0 | 1 | 2, a: number, b: number): number => c[k] + f[k] * reach + side[k] * w * a + up[k] * h * b;
  const corner = (a: number, b: number): Vec3 => [at(0, a, b), at(1, a, b), at(2, a, b)];
  return [corner(1, 1), corner(-1, 1), corner(-1, -1), corner(1, -1)];
}

/** The field of view of each camera, as lines from its center. */
export function drawCameras(ctx: CanvasRenderingContext2D, p: Paint): void {
  if (state.lit) return;
  for (const o of cameras()) {
    const from = project(centerOf(o), state.view);
    const ends = frustum(o, REACH).map((v) => project(v, state.view));
    const chosen = state.selection?.kind === "object" && state.selection.id === o.id;
    ctx.strokeStyle = chosen ? p.accent : p.muted;
    ctx.lineWidth = chosen ? 1.5 : 1;
    ctx.beginPath();
    for (const end of ends) {
      ctx.moveTo(...from);
      ctx.lineTo(...end);
    }
    for (const [i, end] of ends.entries()) {
      if (i === 0) ctx.moveTo(...end);
      else ctx.lineTo(...end);
    }
    ctx.closePath();
    ctx.stroke();
  }
}
