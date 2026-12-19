// The stones and the blades on a floor that is not flat: real geometry, so that each one takes the light of the pixels from its own side.

import * as THREE from "three";
import type { Floor, Vec3 } from "../../../../core/stage.ts";

/** Per square metre, and the most for one floor: each frame draws every instance. */
const STONES = { density: 900, max: 70_000 };
const BLADES = { density: 1400, max: 110_000 };

/** A fixed seed: the floor looks the same at each build. */
export function random(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s * 1_664_525 + 1_013_904_223) % 4_294_967_296;
    return s / 4_294_967_296;
  };
}

/** A blade of unit height, its base on 0, with a bend at half height. */
function blade(): THREE.BufferGeometry {
  const w = 0.5;
  const points = [-w, 0, 0, w, 0, 0, -w * 0.6, 0.06, 0.5, w * 0.6, 0.06, 0.5, 0, 0.2, 1];
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
  geometry.setIndex([0, 1, 2, 1, 3, 2, 2, 3, 4]);
  geometry.computeVertexNormals();
  return geometry;
}

/** A mesh that the pointer goes through: a ray test on each instance would make the pick slow. */
function deaf(mesh: THREE.InstancedMesh): THREE.InstancedMesh {
  mesh.raycast = () => {
    // The pointer takes the floor under it.
  };
  mesh.receiveShadow = true;
  mesh.castShadow = false;
  return mesh;
}

/** `dark` is the color without light, in the lit view: the light of the pixels adds to it. */
function material(lit: boolean, side: THREE.Side): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({ roughness: 1, side, emissive: lit ? 0x0a_0a_0c : 0x000000 });
}

function stones(x: number, y: number, lit: boolean): THREE.InstancedMesh {
  const count = Math.min(STONES.max, Math.round(x * y * STONES.density));
  const mesh = deaf(new THREE.InstancedMesh(new THREE.IcosahedronGeometry(0.5, 0), material(lit, THREE.FrontSide), count));
  const next = random(7);
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const c = new THREE.Color();
  const turn = new THREE.Euler();
  for (let i = 0; i < count; i += 1) {
    const size = 0.012 + next() * 0.022;
    const scale = new THREE.Vector3(size * (0.8 + next() * 0.5), size * (0.7 + next() * 0.4), size * (0.35 + next() * 0.25));
    q.setFromEuler(turn.set((next() - 0.5) * 0.5, (next() - 0.5) * 0.5, next() * Math.PI * 2));
    mesh.setMatrixAt(i, m.compose(new THREE.Vector3(next() * x, next() * y, scale.z * 0.25), q, scale));
    const shade = 0.42 + next() * 0.4;
    const warm = next() * 0.07;
    mesh.setColorAt(i, c.setRGB(shade + warm, shade + warm / 2, shade - warm / 2, THREE.SRGBColorSpace));
  }
  return mesh;
}

function blades(x: number, y: number, lit: boolean): THREE.InstancedMesh {
  const count = Math.min(BLADES.max, Math.round(x * y * BLADES.density));
  const mesh = deaf(new THREE.InstancedMesh(blade(), material(lit, THREE.DoubleSide), count));
  const next = random(11);
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const c = new THREE.Color();
  const turn = new THREE.Euler();
  for (let i = 0; i < count; i += 1) {
    const height = 0.04 + next() * 0.07;
    q.setFromEuler(turn.set((next() - 0.5) * 0.4, (next() - 0.5) * 0.4, next() * Math.PI * 2, "ZXY"));
    mesh.setMatrixAt(i, m.compose(new THREE.Vector3(next() * x, next() * y, 0), q, new THREE.Vector3(0.006 + next() * 0.006, height, height)));
    c.setHSL((80 + next() * 35) / 360, 0.4 + next() * 0.25, 0.26 + next() * 0.22, THREE.SRGBColorSpace);
    mesh.setColorAt(i, c);
  }
  return mesh;
}

/** The stones or the blades of `floor` on a floor of `size`. Empty for a flat floor. */
export function cover(floor: Floor, size: Vec3, lit: boolean): THREE.Object3D[] {
  if (floor === "gravel") return [stones(size[0], size[1], lit)];
  if (floor === "grass") return [blades(size[0], size[1], lit)];
  return [];
}
