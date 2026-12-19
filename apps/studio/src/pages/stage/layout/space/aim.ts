// The cameras of the 3D view. The iso camera gives each point the place on the screen that `project` in `iso.ts` gives it,
// so that the overlay and the pointer of the editor meet the 3D view.

import * as THREE from "three";
import { type Look, type View, object, state } from "../model.ts";
import { aimOf, centerOf, fovOf } from "../camera.ts";
import { rotate, toViewer } from "../iso.ts";

const C = Math.cos(Math.PI / 6);
const S = Math.sin(Math.PI / 6);
const RAD = Math.PI / 180;

type Side = "front" | "right" | "back" | "left";

/** The direction from the room to the eye of each side, on the floor. */
const SIDES: Record<Side, [number, number]> = { front: [0, 1], back: [0, -1], right: [1, 0], left: [-1, 0] };
const SIDE_FOV = 40;
/** The angle of the eye of a side view above the floor, in degrees. */
const ELEVATION = 22;

export const isSide = (look: Look): look is Side => look in SIDES;

/**
 * The projection matrix is the map from room space to clip space, times the place of the camera.
 * The renderer multiplies it by the inverse of that place, so the shaders still get a true view space.
 */
export function aimIso(camera: THREE.OrthographicCamera, view: View, width: number, height: number): void {
  const [x, y, z] = state.size;
  const center = new THREE.Vector3(x / 2, y / 2, z / 2);
  const eye = new THREE.Vector3(...toViewer(view)).normalize();
  camera.position.copy(center).addScaledVector(eye, 50);
  camera.up.set(0, 0, 1);
  camera.lookAt(center);
  camera.updateMatrixWorld();
  // u and v as functions of x and y: the columns of the quarter turn.
  const [ux, vx] = rotate(1, 0, view.rot);
  const [uy, vy] = rotate(0, 1, view.rot);
  const k = view.scale;
  const [ax, ay] = [(2 * k * C) / width, (2 * k) / height];
  // The depth runs from the viewer: a larger u + v + z is nearer. Every light and block stays inside `reach`.
  const reach = 2 * (x + y + z) + 20;
  // Screen x = ox + k C (v - u), screen y = oy + k (S (u + v) - z), then to -1 .. 1 with y up.
  const world = new THREE.Matrix4().set(
    ax * (vx - ux), ax * (vy - uy), 0, (2 * view.ox) / width - 1,
    -ay * S * (ux + vx), -ay * S * (uy + vy), ay, 1 - (2 * view.oy) / height,
    -(ux + vx) / reach, -(uy + vy) / reach, -1 / reach, 0,
    0, 0, 0, 1,
  );
  camera.projectionMatrix.multiplyMatrices(world, camera.matrixWorld);
  camera.projectionMatrixInverse.copy(camera.projectionMatrix).invert();
}

export function aimSide(camera: THREE.PerspectiveCamera, side: Side, aspect: number): void {
  const [x, y, z] = state.size;
  const center = new THREE.Vector3(x / 2, y / 2, z * 0.4);
  const radius = 0.5 * Math.hypot(x, y, z);
  const half = Math.min(SIDE_FOV / 2, Math.atan(Math.tan((SIDE_FOV / 2) * RAD) * aspect) / RAD);
  const distance = radius / Math.sin(half * RAD);
  const e = ELEVATION * RAD;
  const [dx, dy] = SIDES[side];
  camera.fov = SIDE_FOV;
  camera.aspect = aspect;
  camera.up.set(0, 0, 1);
  camera.position.set(center.x + dx * distance * Math.cos(e), center.y + dy * distance * Math.cos(e), center.z + distance * Math.sin(e));
  camera.near = Math.max(0.05, distance - radius * 1.5);
  camera.far = distance + radius * 2;
  camera.lookAt(center);
  camera.updateProjectionMatrix();
}

export function aimCamera(camera: THREE.PerspectiveCamera, id: string, aspect: number): void {
  const o = object(id);
  if (!o) return;
  const at = centerOf(o);
  const aim = aimOf(o);
  camera.fov = fovOf(o);
  camera.aspect = aspect;
  // A camera that looks straight up or down takes `y` as the top of its view.
  if (Math.abs(aim[2]) > 0.999) camera.up.set(0, 1, 0);
  else camera.up.set(0, 0, 1);
  camera.position.set(...at);
  camera.near = 0.02;
  camera.far = 2 * Math.hypot(...state.size) + 1;
  camera.lookAt(at[0] + aim[0], at[1] + aim[1], at[2] + aim[2]);
  camera.updateProjectionMatrix();
}
