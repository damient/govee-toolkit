// The leaves of a tree in the 3D view: square cards that each show a cluster of leaves, in one instanced mesh.
// `alphaTest` cuts each card to the shape of its leaves, also in the shadow map: the light of a lamp goes through the gaps.

import * as THREE from "three";
import type { Block, Vec3 } from "../../../../core/stage.ts";
import { random } from "./cover.ts";
import { surface } from "./tone.ts";

/** Cards per cubic metre of crown, and the bounds for one tree: each frame draws every card. */
const CARDS = { density: 1400, min: 60, max: 3000 };
/** The side of a card, in metres: it grows with the gap between two cards, so that a large crown stays full. */
const SIDE = { min: 0.14, max: 0.6, gaps: 1.8 };
/** The side of the texture, in pixels. */
const PIXELS = 128;
/** The leaves cover most of a card: a small mip level keeps an alpha above `alphaTest`, so a far crown stays full. */
const PER_CARD = 9;

let shared: THREE.CanvasTexture<OffscreenCanvas> | null = null;

function draw(g: OffscreenCanvasRenderingContext2D): void {
  const next = random(3);
  for (let k = 0; k < PER_CARD; k += 1) {
    const turn = (k / PER_CARD) * Math.PI * 2 + next() * 0.6;
    const out = PIXELS * (0.04 + next() * 0.16);
    const half = PIXELS * (0.18 + next() * 0.08);
    const shade = Math.round(200 + next() * 55);
    g.save();
    g.translate(PIXELS / 2 + Math.cos(turn) * out, PIXELS / 2 + Math.sin(turn) * out);
    g.rotate(turn + (next() - 0.5) * 0.8);
    g.beginPath();
    g.moveTo(-half, 0);
    g.quadraticCurveTo(0, -half * 0.8, half, 0);
    g.quadraticCurveTo(0, half * 0.8, -half, 0);
    g.fillStyle = `rgb(${shade}, ${shade}, ${shade})`;
    g.fill();
    g.strokeStyle = "rgba(0, 0, 0, 0.25)";
    g.lineWidth = PIXELS / 80;
    g.beginPath();
    g.moveTo(-half * 0.9, 0);
    g.lineTo(half * 0.9, 0);
    g.stroke();
    g.restore();
  }
}

/** Light leaves on a clear ground: the instance color and the color of the block tint them. `free` does not dispose a texture, so all trees share it. */
function texture(): THREE.Texture {
  if (shared) return shared;
  const canvas = new OffscreenCanvas(PIXELS, PIXELS);
  const g = canvas.getContext("2d");
  if (g) draw(g);
  shared = new THREE.CanvasTexture(canvas);
  shared.colorSpace = THREE.SRGBColorSpace;
  return shared;
}

/** The same tree draws the same leaves at each build. */
function seedOf(id: string): number {
  let h = 2_166_136_261;
  for (const ch of id) h = Math.imul(h ^ (ch.codePointAt(0) ?? 0), 16_777_619) >>> 0;
  return h;
}

function cards(o: Block, center: THREE.Vector3, size: Vec3): THREE.InstancedMesh {
  const [w, d, c] = size;
  const volume = (Math.PI / 6) * w * d * c;
  const count = Math.min(CARDS.max, Math.max(CARDS.min, Math.round(volume * CARDS.density)));
  const material = surface(o.color, undefined, THREE.DoubleSide);
  material.map = texture();
  material.alphaTest = 0.5;
  // With the multisample buffer of the renderer, the edge of a leaf is smooth.
  material.alphaToCoverage = true;
  const across = Math.min(SIDE.max, Math.max(SIDE.min, Math.cbrt(volume / count) * SIDE.gaps));
  const mesh = new THREE.InstancedMesh(new THREE.PlaneGeometry(1, 1), material, count);
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  mesh.raycast = () => {
    // The hull takes the pointer: a ray test on each card would make the pick slow, and miss in the gaps.
  };
  const next = random(seedOf(o.id));
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const turn = new THREE.Euler();
  const at = new THREE.Vector3();
  const tint = new THREE.Color();
  for (let i = 0; i < count; i += 1) {
    const z = 2 * next() - 1;
    const around = next() * Math.PI * 2;
    const flat = Math.sqrt(1 - z * z);
    // Most cards sit near the surface of the crown, as on a real tree.
    const reach = 1 - 0.6 * next() ** 2;
    at.set(center.x + flat * Math.cos(around) * reach * (w / 2), center.y + flat * Math.sin(around) * reach * (d / 2), center.z + z * reach * (c / 2));
    q.setFromEuler(turn.set(next() * Math.PI, next() * Math.PI, next() * Math.PI * 2));
    const side = across * (0.8 + next() * 0.4);
    mesh.setMatrixAt(i, m.compose(at, q, new THREE.Vector3(side, side, side)));
    // A card deep in the crown is darker. The instance color multiplies the color of the block.
    const shade = (0.75 + next() * 0.4) * (0.55 + 0.45 * reach);
    const warm = (next() - 0.5) * 0.16;
    mesh.setColorAt(i, tint.setRGB(shade * (1 + warm), shade, shade * (1 - warm)));
  }
  return mesh;
}

/** The leaves that fill the ellipsoid of `size` at `position`, and an invisible hull that the pointer takes as block `o`. */
export function foliage(o: Block, position: Vec3, size: Vec3): THREE.Object3D[] {
  if (size[2] <= 0) return [];
  const center = new THREE.Vector3(position[0] + size[0] / 2, position[1] + size[1] / 2, position[2] + size[2] / 2);
  const hull = new THREE.Mesh(new THREE.SphereGeometry(0.5, 16, 10), new THREE.MeshBasicMaterial());
  hull.visible = false;
  hull.userData.block = o.id;
  hull.position.copy(center);
  hull.scale.set(...size);
  return [cards(o, center, size), hull];
}
