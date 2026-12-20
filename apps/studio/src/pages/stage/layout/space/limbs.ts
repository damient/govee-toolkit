import * as THREE from "three";
import type { Block } from "../../../../core/stage.ts";
import { BARK, TAPER, limbs } from "../tree.ts";
import { surface } from "./tone.ts";

/** The trunk and the branches of a tree, in one instanced mesh of tapered cylinders. The pointer takes it as block `o`. */
export function limbMesh(o: Block): THREE.InstancedMesh {
  const all = limbs(o);
  // A unit limb: 1 m long on `y`, 1 m wide at its base.
  const geometry = new THREE.CylinderGeometry(TAPER / 2, 0.5, 1, 8).translate(0, 0.5, 0);
  const mesh = new THREE.InstancedMesh(geometry, surface(BARK), all.length);
  mesh.userData.block = o.id;
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  const up = new THREE.Vector3(0, 1, 0);
  const [from, to, q, m] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Quaternion(), new THREE.Matrix4()];
  all.forEach((limb, i) => {
    from.set(...limb.from);
    to.set(...limb.to).sub(from);
    const length = to.length();
    q.setFromUnitVectors(up, length > 0 ? to.normalize() : up);
    // The base of each limb sinks into its parent by its radius: the joint shows no gap.
    from.addScaledVector(to, -Math.min(limb.radius, length / 4));
    mesh.setMatrixAt(i, m.compose(from, q, new THREE.Vector3(2 * limb.radius, length + Math.min(limb.radius, length / 4), 2 * limb.radius)));
  });
  return mesh;
}
