// The textures of a floor that is not flat. A canvas draws each one at the first use: the repository holds no image of a floor.

import * as THREE from "three";
import type { Floor } from "../../../../core/stage.ts";

/** The pixels of a tile. A tile covers `TILE` metres of the floor. */
const SIDE = 512;
const TILE = 1;
/** The depth of the relief: the light of a pixel shows the stones and the blades. */
const BUMP = 3;

type Pen = OffscreenCanvasRenderingContext2D;

/** A fixed seed: the floor looks the same at each build. */
function random(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s * 1_664_525 + 1_013_904_223) % 4_294_967_296;
    return s / 4_294_967_296;
  };
}

/** Draws `draw` at `x, y` and at its copies across the edges, so that the tile repeats without a seam. */
function wrapped(x: number, y: number, draw: (x: number, y: number) => void): void {
  for (const dx of [-SIDE, 0, SIDE]) for (const dy of [-SIDE, 0, SIDE]) draw(x + dx, y + dy);
}

/** `color` gets the stones, `height` their relief: a dome per stone, the gaps low. */
function gravel(color: Pen, height: Pen): void {
  const next = random(7);
  color.fillStyle = "rgb(58, 54, 49)";
  color.fillRect(0, 0, SIDE, SIDE);
  height.fillStyle = "rgb(0, 0, 0)";
  height.fillRect(0, 0, SIDE, SIDE);
  for (let i = 0; i < 2600; i += 1) {
    const [x, y] = [next() * SIDE, next() * SIDE];
    const r = 3 + next() * 7;
    const [squash, turn] = [0.55 + next() * 0.45, next() * Math.PI];
    const shade = 105 + next() * 95;
    const warm = next() * 18;
    const top = 140 + next() * 115;
    wrapped(x, y, (px, py) => {
      color.fillStyle = `rgb(${String(shade + warm)}, ${String(shade + warm / 2)}, ${String(shade - warm / 2)})`;
      color.beginPath();
      color.ellipse(px, py, r, r * squash, turn, 0, Math.PI * 2);
      color.fill();
      const dome = height.createRadialGradient(px, py, 0, px, py, r);
      dome.addColorStop(0, `rgb(${String(top)}, ${String(top)}, ${String(top)})`);
      dome.addColorStop(1, "rgb(20, 20, 20)");
      height.fillStyle = dome;
      height.beginPath();
      height.ellipse(px, py, r, r * squash, turn, 0, Math.PI * 2);
      height.fill();
    });
  }
}

/** `color` gets the blades, `height` their relief: a blade stands above the soil. */
function grass(color: Pen, height: Pen): void {
  const next = random(11);
  color.fillStyle = "rgb(60, 96, 42)";
  color.fillRect(0, 0, SIDE, SIDE);
  height.fillStyle = "rgb(30, 30, 30)";
  height.fillRect(0, 0, SIDE, SIDE);
  for (const pen of [color, height]) pen.lineCap = "round";
  for (let i = 0; i < 9000; i += 1) {
    const [x, y] = [next() * SIDE, next() * SIDE];
    const [length, lean] = [5 + next() * 9, (next() - 0.5) * 6];
    const width = 1 + next() * 1.5;
    const tone = `hsl(${String(80 + next() * 30)}, ${String(40 + next() * 25)}%, ${String(32 + next() * 24)}%)`;
    const top = 90 + next() * 165;
    wrapped(x, y, (px, py) => {
      const blade = height.createLinearGradient(px, py, px + lean, py - length);
      blade.addColorStop(0, "rgb(40, 40, 40)");
      blade.addColorStop(1, `rgb(${String(top)}, ${String(top)}, ${String(top)})`);
      for (const [pen, ink] of [
        [color, tone],
        [height, blade],
      ] as const) {
        pen.lineWidth = width;
        pen.strokeStyle = ink;
        pen.beginPath();
        pen.moveTo(px, py);
        pen.lineTo(px + lean, py - length);
        pen.stroke();
      }
    });
  }
}

interface Maps {
  color: THREE.Texture;
  height: THREE.Texture;
}

function tiled(canvas: OffscreenCanvas): THREE.Texture {
  const texture = new THREE.CanvasTexture(canvas);
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.anisotropy = 8;
  return texture;
}

const made = new Map<Floor, Maps>();

/** The textures of `floor` for a floor of `x` by `y` metres. `null` for a flat floor. */
export function floorMaps(floor: Floor, x: number, y: number): Maps | null {
  if (floor === "flat") return null;
  let maps = made.get(floor);
  if (!maps) {
    const [paint, relief] = [new OffscreenCanvas(SIDE, SIDE), new OffscreenCanvas(SIDE, SIDE)];
    const [color, height] = [paint.getContext("2d"), relief.getContext("2d")];
    if (!color || !height) return null;
    (floor === "gravel" ? gravel : grass)(color, height);
    maps = { color: tiled(paint), height: tiled(relief) };
    maps.color.colorSpace = THREE.SRGBColorSpace;
    made.set(floor, maps);
  }
  for (const texture of [maps.color, maps.height]) texture.repeat.set(x / TILE, y / TILE);
  return maps;
}

/** The floor with a texture. The lit view keeps it dark: the light of the pixels shows it. */
export function texturedFloor(maps: Maps, lit: boolean): THREE.MeshStandardMaterial {
  const material = new THREE.MeshStandardMaterial({ map: maps.color, bumpMap: maps.height, bumpScale: BUMP, roughness: 1, emissive: 0xffffff, emissiveMap: maps.color });
  if (lit) {
    material.color.setRGB(0.85, 0.85, 0.85);
    material.emissiveIntensity = 0.1;
  } else material.emissiveIntensity = 0.55;
  return material;
}
