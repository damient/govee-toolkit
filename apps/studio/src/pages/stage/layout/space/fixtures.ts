// The meshes of the lights, from their bodies (`bodies.ts`). A body casts no shadow: the light of a lamp starts inside it.

import * as THREE from "three";
import type { Placed } from "../../../../core/stage.ts";
import { type Body, bodiesOf, caseAxes } from "../bodies.ts";
import { FACE } from "../flood.ts";
import { hue, state } from "../model.ts";
import { UNIT } from "./build.ts";
import { ghost, glowing } from "./tone.ts";

/** The case of a flood light, dark. Its face takes the color of the light. */
const CASE = 0x2c_2e_35;
/** The diffuser of a lamp in the lit view: the pixels on it give the color. */
const DIFFUSER = 0xe0_e0_e6;

function ball(body: Extract<Body, { ball: unknown }>, material: THREE.Material): THREE.Mesh {
  const mesh = new THREE.Mesh(UNIT.sphere, material);
  mesh.position.set(...body.ball);
  mesh.scale.setScalar(body.r * 2);
  return mesh;
}

function rod(body: Extract<Body, { a: unknown }>, material: THREE.Material): THREE.Mesh {
  const from = new THREE.Vector3(...body.a);
  const to = new THREE.Vector3(...body.b);
  const mesh = new THREE.Mesh(new THREE.CylinderGeometry(body.r, body.r, Math.max(from.distanceTo(to), 1e-3), 24), material);
  mesh.position.copy(from.clone().add(to).multiplyScalar(0.5));
  mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), to.clone().sub(from).normalize());
  return mesh;
}

/** A box with its front face in `face`. The faces of a box geometry go +x, -x, +y, -y, +z, -z: the front is +z. */
function lightCase(body: Extract<Body, { center: unknown }>, face: THREE.Material): THREE.Mesh {
  const dark = new THREE.MeshStandardMaterial({ color: CASE, roughness: 0.7 });
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(FACE.width, FACE.height, FACE.depth), [dark, dark, dark, dark, face, dark]);
  const [w, h, f] = caseAxes(body.front).map((v) => new THREE.Vector3(...v));
  if (w && h && f) mesh.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(w, h, f));
  mesh.position.set(...body.center).addScaledVector(new THREE.Vector3(...body.front), -FACE.depth / 2);
  return mesh;
}

function meshOf(body: Body, material: () => THREE.Material): THREE.Mesh {
  if ("ball" in body) return ball(body, material());
  if ("a" in body) return rod(body, material());
  return lightCase(body, material());
}

/** The editor shows each light in its color. The lit view shows a lamp as its diffuser and a flood light as its case: the pixels show the rest. */
function lightMeshes(l: Placed, see: number): THREE.Mesh[] {
  const bodies = bodiesOf(l);
  if (!state.lit) return bodies.map((b) => meshOf(b, () => glowing(hue(l.device), see)));
  return bodies.flatMap((b) => {
    if ("center" in b) return [meshOf(b, () => new THREE.MeshStandardMaterial({ color: CASE }))];
    if ("a" in b && b.r > 0.03) return [meshOf(b, () => new THREE.MeshStandardMaterial({ color: DIFFUSER, roughness: 1 }))];
    return [];
  });
}

/** The lights of the room. */
export const fixtures = (): THREE.Object3D[] => state.lights.flatMap((l) => lightMeshes(l, 1));

/** The light that the place tool shows under the pointer. */
export function ghostLight(): THREE.Object3D[] {
  const out = state.ghost ? lightMeshes(state.ghost, 0.45) : [];
  for (const mesh of out) for (const m of [mesh.material].flat()) ghost(m);
  return out;
}
