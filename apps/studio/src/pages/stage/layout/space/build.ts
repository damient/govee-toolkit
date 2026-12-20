// The meshes of the room and of its blocks. Room space is `x` right, `y` deep, `z` up, in metres: every view sets `z` as up.

import * as THREE from "three";
import type { Block, Vec3 } from "../../../../core/stage.ts";
import { type Part, partsOf, solid } from "../furniture.ts";
import { BODY, facingOf } from "../tv.ts";
import { marked, state } from "../model.ts";
import { ROOM, color, ghost, surface } from "./tone.ts";
import { aimOf, centerOf, fovLines } from "../camera.ts";
import { floorMaps, texturedFloor } from "./floor.ts";
import { cover } from "./cover.ts";
import { foliage } from "./foliage.ts";
import { limbMesh } from "./limbs.ts";
import { trunkOf } from "../tree.ts";

const LENS = "#111216";
const FOV_LINE = 0x4f_9c_ff;

export interface Colors {
  floor: string;
  wallA: string;
  wallB: string;
  grid: string;
  accent: string;
}

/** A unit shape, centered on 0, that `place` stretches to a box. */
export const UNIT = {
  box: new THREE.BoxGeometry(1, 1, 1),
  cylinder: new THREE.CylinderGeometry(0.5, 0.5, 1, 40).rotateX(Math.PI / 2),
  sphere: new THREE.SphereGeometry(0.5, 32, 20),
};

function place(mesh: THREE.Object3D, position: Vec3, size: Vec3): THREE.Object3D {
  mesh.position.set(position[0] + size[0] / 2, position[1] + size[1] / 2, position[2] + size[2] / 2);
  mesh.scale.set(Math.max(size[0], 1e-3), Math.max(size[1], 1e-3), Math.max(size[2], 1e-3));
  return mesh;
}

/** A tube of unit height and unit outer diameter. `wall` is in metres, on the thinner side. */
function tube(size: Vec3, wall: number): THREE.BufferGeometry {
  const inner = Math.max(0.01, 0.5 - wall / Math.max(1e-3, Math.min(size[0], size[1])));
  const ring = new THREE.Shape().absarc(0, 0, 0.5, 0, Math.PI * 2);
  ring.holes.push(new THREE.Path().absarc(0, 0, inner, 0, Math.PI * 2, true));
  return new THREE.ExtrudeGeometry(ring, { depth: 1, bevelEnabled: false, curveSegments: 40 }).translate(0, 0, -0.5);
}

/** A mesh that the pointer can take as block `id`. */
function solidMesh(geometry: THREE.BufferGeometry, material: THREE.Material, id: string, shadow = true): THREE.Mesh {
  const mesh = new THREE.Mesh(geometry, material);
  mesh.userData.block = id;
  mesh.castShadow = shadow;
  mesh.receiveShadow = true;
  return mesh;
}

/** A hollow cylinder lets the light of a lamp inside it out through its opening: it casts no shadow. */
function partMesh(q: Part, id: string): THREE.Object3D {
  const hollow = q.shape === "cylinder" && q.wall !== undefined;
  const geometry = hollow ? tube(q.size, q.wall ?? 0) : UNIT[q.shape ?? "box"];
  return place(solidMesh(geometry, surface(q.color), id, !hollow), q.position, q.size);
}

/** A screen: a dark body, and its panel on the front, in the color of the block. */
function screen(o: Block): THREE.Object3D[] {
  const body = place(solidMesh(UNIT.box, surface(BODY), o.id), o.position, o.size);
  const [fx, fy] = facingOf(o);
  const bezel = Math.min(0.05, o.size[2] * 0.12);
  const [w, d, h] = o.size;
  const panel = solidMesh(new THREE.PlaneGeometry(fx === 0 ? w - 2 * bezel : d - 2 * bezel, h - 2 * bezel), new THREE.MeshBasicMaterial({ color: color(o.color) }), o.id, false);
  // Order ZXY applies the turn about `x` first: the normal of the plane goes from +z to +y, then turns to the front.
  panel.rotation.set(-Math.PI / 2, 0, Math.atan2(fy, fx) - Math.PI / 2, "ZXY");
  panel.position.set(o.position[0] + w / 2 + fx * (w / 2 + 0.002), o.position[1] + d / 2 + fy * (d / 2 + 0.002), o.position[2] + h / 2);
  return [body, panel];
}

/** A camera: a body and a lens in front, turned to its aim. `size` gives the side, the height and the depth of the body. */
function camera(o: Block): THREE.Object3D[] {
  const [w, d, h] = o.size;
  const group = new THREE.Group();
  const at = centerOf(o);
  const aim = aimOf(o);
  group.position.set(...at);
  // A camera that looks straight up or down takes `y` as the top of its body.
  group.up.set(0, Math.abs(aim[2]) > 0.999 ? 1 : 0, Math.abs(aim[2]) > 0.999 ? 0 : 1);
  group.lookAt(at[0] + aim[0], at[1] + aim[1], at[2] + aim[2]);
  // In the frame of the group, +z is the aim and +y is the top.
  const body = solidMesh(UNIT.box, surface(o.color), o.id);
  body.scale.set(w, h, d * 0.7);
  body.position.z = -d * 0.15;
  const lens = solidMesh(UNIT.cylinder, surface(LENS), o.id);
  const r = Math.min(w, h) * 0.32;
  lens.scale.set(2 * r, 2 * r, d * 0.4);
  // The front of the lens is at 0.6 d: `lensTip` in `camera.ts` starts the field of view there.
  lens.position.z = d * 0.4;
  group.add(body, lens);
  return [group];
}

/** The field of view of a camera, in blue. The depth test puts the lines behind the body of the camera. */
function fovMesh(o: Block): THREE.Object3D {
  const geometry = new THREE.BufferGeometry().setFromPoints(fovLines(o).map((v) => new THREE.Vector3(...v)));
  return new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color: FOV_LINE }));
}

function blockMeshes(o: Block): THREE.Object3D[] {
  if (o.kind === "screen") return screen(o);
  if (o.kind === "camera") return camera(o);
  const pieces = partsOf(o) ?? [{ position: o.position, size: o.size, color: o.color }];
  const meshes = pieces.map((q) => partMesh(q, o.id));
  if (o.kind !== "tree") return meshes;
  meshes.push(limbMesh(o));
  if (o.leaves === false) return meshes;
  const [x, y, z] = o.position;
  const base = trunkOf(o);
  return [...meshes, ...foliage(o, [x, y, z + base], [o.size[0], o.size[1], o.size[2] - base])];
}

/** The edges of the box of the selected block. */
function outline(o: Block, accent: string): THREE.Object3D {
  const lines = new THREE.LineSegments(new THREE.EdgesGeometry(UNIT.box), new THREE.LineBasicMaterial({ color: color(accent) }));
  return place(lines, o.position, o.size);
}

/** The block that the block tool draws, see-through. The pointer does not take it. */
function draft(o: Block): THREE.Object3D[] {
  const meshes = blockMeshes(o);
  for (const mesh of meshes) {
    mesh.userData = {};
    const material: unknown = "material" in mesh ? mesh.material : null;
    if (material instanceof THREE.Material) ghost(material);
  }
  return meshes;
}

const shownOf = (skip: string | null): Block[] => state.objects.filter((o) => o.id !== skip && (!state.lit || solid(o)));

/** `skip` leaves out a block: the camera that a view looks through. The lit view leaves out the screen and the cameras. */
export function blocks(skip: string | null): THREE.Object3D[] {
  const shown = shownOf(skip);
  const out = shown.flatMap((o) => blockMeshes(o));
  // A camera view shows the room, not the field of view of the other cameras.
  if (!state.lit && skip === null) out.push(...shown.filter((o) => o.kind === "camera").map((o) => fovMesh(o)));
  return out;
}

/** The outlines of the marked blocks and the draft block. A pointer move changes them: they build apart from `blocks`. */
export function marks(skip: string | null, accent: string): THREE.Object3D[] {
  const out = !state.lit && skip === null ? shownOf(skip).filter((o) => marked({ kind: "object", id: o.id })).map((o) => outline(o, accent)) : [];
  if (state.draft) out.push(...draft(state.draft));
  return out;
}

function plane(w: number, h: number, material: THREE.Material, at: Vec3, turn: Vec3): THREE.Mesh {
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(w, h), material);
  mesh.position.set(...at);
  // Order ZXY applies the turn about `x` first, then the turn about `z`.
  mesh.rotation.set(...turn, "ZXY");
  mesh.receiveShadow = true;
  return mesh;
}

const AXES: [Vec3, number][] = [
  [[0.6, 0, 0.004], 0xe0_6c_75],
  [[0, 0.6, 0.004], 0x98_c3_79],
  [[0, 0, 0.6], 0x61_af_ef],
];

/** The grid every 50 cm on the floor, and the axes at the origin. */
function guides(grid: string): THREE.Object3D[] {
  const [x, y] = state.size;
  const lines: number[] = [];
  for (let u = 0; u <= x + 1e-6; u += 0.5) lines.push(u, 0, 0.002, u, y, 0.002);
  for (let v = 0; v <= y + 1e-6; v += 0.5) lines.push(0, v, 0.002, x, v, 0.002);
  const geometry = new THREE.BufferGeometry().setAttribute("position", new THREE.Float32BufferAttribute(lines, 3));
  const out: THREE.Object3D[] = [new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color: color(grid) }))];
  for (const [end, hex] of AXES) {
    const axis = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0.004), new THREE.Vector3(...end)]);
    out.push(new THREE.Line(axis, new THREE.LineBasicMaterial({ color: hex })));
  }
  return out;
}

/** The floor, the walls and the ceiling, which face the inside of the room: a view from outside sees through the near ones. */
export function room(colors: Colors): THREE.Object3D[] {
  const [x, y, z] = state.size;
  const lit = state.lit;
  // The editor shows each surface of the room in the color of the theme, also in the shade: the light adds to it.
  const wall = (css: string, dark: string): THREE.Material => (lit ? surface(css, dark) : new THREE.MeshStandardMaterial({ color: color(css), emissive: color(css), roughness: 0.9 }));
  const maps = floorMaps(state.floor, x, y);
  const ground = maps ? texturedFloor(maps, lit) : wall(colors.floor, ROOM.floor);
  const out: THREE.Object3D[] = [plane(x, y, ground, [x / 2, y / 2, 0], [0, 0, 0]), ...cover(state.floor, state.size, lit)];
  if (!state.outdoor) {
    out.push(
      plane(x, z, wall(colors.wallB, ROOM.wallB), [x / 2, 0, z / 2], [-Math.PI / 2, 0, 0]),
      plane(x, z, wall(colors.wallB, ROOM.wallB), [x / 2, y, z / 2], [-Math.PI / 2, 0, Math.PI]),
      plane(y, z, wall(colors.wallA, ROOM.wallA), [0, y / 2, z / 2], [-Math.PI / 2, 0, -Math.PI / 2]),
      plane(y, z, wall(colors.wallA, ROOM.wallA), [x, y / 2, z / 2], [-Math.PI / 2, 0, Math.PI / 2]),
      plane(x, y, wall(colors.wallA, ROOM.wallA), [x / 2, y / 2, z], [Math.PI, 0, 0]),
    );
  }
  return lit ? out : [...out, ...guides(colors.grid)];
}

/** Frees the geometries and the materials of `group`, except the shared unit shapes. */
export function free(group: THREE.Object3D): void {
  const shared = new Set<unknown>(Object.values(UNIT));
  group.traverse((node) => {
    // An instanced mesh holds the buffer of its matrices apart from its geometry.
    if (node instanceof THREE.InstancedMesh) node.dispose();
    // A light that casts a shadow holds its shadow map apart.
    if (node instanceof THREE.Light) node.dispose();
    if (!("geometry" in node && "material" in node)) return;
    const geometry: unknown = node.geometry;
    const materials: unknown[] = [node.material].flat();
    if (geometry instanceof THREE.BufferGeometry && !shared.has(geometry)) geometry.dispose();
    for (const m of materials) if (m instanceof THREE.Material) m.dispose();
  });
  group.clear();
}
