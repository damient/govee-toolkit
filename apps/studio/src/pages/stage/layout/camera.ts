import type { Block, Vec3 } from "../../../core/stage.ts";
import { defaultFront, frontAngles, frontVector, unit } from "./angles.ts";
import { type Look, object, state } from "./model.ts";
import { triple } from "./fields.ts";
import { marks } from "./marks.ts";
import { FOV, ratioOf } from "./lens.ts";

/** The length of the lines that show the field of view in the iso view, and the half width of their frame at most, in metres. */
const REACH = 0.3;
const SPAN = 0.15;
import { t } from "../../../core/i18n.ts";


export const isCamera = (o: Block): boolean => o.kind === "camera";

export const centerOf = (o: Block): Vec3 => [o.position[0] + o.size[0] / 2, o.position[1] + o.size[1] / 2, o.position[2] + o.size[2] / 2];

/** A unit vector. A camera without `facing` looks at the middle of the room, level. */
export const aimOf = (o: Block): Vec3 => unit(o.facing) ?? defaultFront(centerOf(o), state.size);

export const fovOf = (o: Block): number => o.fov ?? FOV;

/** The look of a camera gives that camera, the other looks give `null`. */
export const lensOf = (look: Look): Block | null => (look.startsWith("camera:") ? (object(look.slice(7)) ?? null) : null);

export const cameras = (): Block[] => state.objects.filter(isCamera);

/** The turn and the tilt of the aim. The lens is in the bar of the camera view. */
export function cameraFields(o: Block): HTMLElement[] {
  const keys = ["turn", "tilt"] as const;
  const angles = frontAngles(aimOf(o));
  return [
    triple(t("stage.camera.aim"), [marks.turn(), marks.tilt()], keys.map((k) => Math.round(angles[k] * 10) / 10), (i, v) => {
      const key = keys[i];
      if (key === undefined) return;
      angles[key] = v;
      o.facing = frontVector(angles);
    }, { step: 1 }),
  ];
}

/** The front of the lens: the body of `build.ts` puts it at 0.6 of the depth of the block before the center. */
export function lensTip(o: Block): Vec3 {
  const [c, f, d] = [centerOf(o), aimOf(o), o.size[1] * 0.6];
  return [c[0] + f[0] * d, c[1] + f[1] * d, c[2] + f[2] * d];
}

/** The four corners of the field of view at `reach` metres from the lens, in the frame of the camera. */
export function frustum(o: Block, reach: number): Vec3[] {
  const f = aimOf(o);
  const side = unit([f[1], -f[0], 0]) ?? [1, 0, 0];
  const up: Vec3 = [side[1] * f[2] - side[2] * f[1], side[2] * f[0] - side[0] * f[2], side[0] * f[1] - side[1] * f[0]];
  const h = Math.tan((fovOf(o) * Math.PI) / 360) * reach;
  const w = h * ratioOf(o);
  const c = lensTip(o);
  const at = (k: 0 | 1 | 2, a: number, b: number): number => c[k] + f[k] * reach + side[k] * w * a + up[k] * h * b;
  const corner = (a: number, b: number): Vec3 => [at(0, a, b), at(1, a, b), at(2, a, b)];
  return [corner(1, 1), corner(-1, 1), corner(-1, -1), corner(1, -1)];
}

/** The field of view as short segments from the lens, then the frame: pairs of ends. A wide lens gets shorter lines, so its frame stays small. */
export function fovLines(o: Block): Vec3[] {
  const spread = Math.tan((fovOf(o) * Math.PI) / 360) * Math.max(1, ratioOf(o));
  const ends = frustum(o, Math.min(REACH, SPAN / spread));
  const c = lensTip(o);
  return ends.flatMap((end, i) => [c, end, end, ends[(i + 1) % ends.length] ?? end]);
}
