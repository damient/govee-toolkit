// The one renderer of the room: the iso view of the editor, a side of the room, or the view of a camera block.

import * as THREE from "three";
import type { Pixel } from "../../../../core/stage.ts";
import { type Look, type Pt, state } from "../model.ts";
import { type Colors, blocks, free, marks, room } from "./build.ts";
import { fixtures, ghostLight } from "./fixtures.ts";
import { type Glow, type GlowParts, glowObjects, glowParts, paintGlow } from "./glow.ts";
import { aimLook } from "./aim.ts";
import { lensOf } from "../camera.ts";
import { ratioOf } from "../lens.ts";
import { color } from "./tone.ts";

export type { Glow } from "./glow.ts";

export interface Space {
  canvas: HTMLCanvasElement;
  render: (look: Look, width: number, height: number, colors: Colors & { canvas: string }) => void;
  /** The block in front at a point of the screen, from the last frame. */
  pick: (s: Pt) => string | null;
  dispose: () => void;
}

/** The light of the room in the lit view, before the pixels add theirs. */
const DUSK = 0.15;

type Builder = (look: Look, colors: Colors, g: Glow | undefined) => GlowParts | null;

/** A group of `content` that builds again only when its key changes. */
function part(content: THREE.Group): (key: string, make: () => THREE.Object3D[]) => void {
  const group = new THREE.Group();
  content.add(group);
  let built: string | null = null;
  return (key, make) => {
    if (key === built) return;
    built = key;
    free(group);
    const made = make();
    if (made.length > 0) group.add(...made);
  };
}

/** The light of the room: the pixels in the lit view, a sky and a sun in the editor. */
function lighting(g: Glow | undefined): [THREE.Object3D[], GlowParts | null] {
  if (!state.lit) {
    const sun = new THREE.DirectionalLight(0xffffff, 0.6);
    sun.position.set(state.size[0] * 0.3, -state.size[1], state.size[2] * 3);
    const sky = new THREE.HemisphereLight(0xffffff, 0x44_44_50, 0.8);
    sky.position.set(0, 0, 1);
    return [[sky, sun], null];
  }
  // A dim light from above gives the walls and the floor a shade of their own before the pixels light them.
  const dusk = new THREE.HemisphereLight(0xc8_cc_ff, 0x20_20_28, DUSK);
  dusk.position.set(0, 0, 1);
  const parts = g ? glowParts(g.pixels) : null;
  return [[dusk, ...(parts ? glowObjects(parts) : [])], parts];
}

/**
 * Fills `content` again where the room, the look or the pixels change. Answers the pixels of the lit view.
 * The room, the blocks and lights, the marks and the light build apart: a pointer move changes only the marks.
 */
function builder(content: THREE.Group): Builder {
  const [base, items, marked, light] = [part(content), part(content), part(content), part(content)];
  let lit: GlowParts | null = null;
  let litPixels: Pixel[] | null = null;
  let pixelsRev = 0;
  return (look, colors, g) => {
    const skip = look.startsWith("camera:") ? look.slice(7) : null;
    const { size, outdoor, floor, objects, lights, lit: on, selection, group, draft, ghost } = state;
    const things = JSON.stringify([objects, lights, on, skip]);
    if ((g?.pixels ?? null) !== litPixels) [litPixels, pixelsRev] = [g?.pixels ?? null, pixelsRev + 1];
    base(JSON.stringify([size, outdoor, floor, on, colors]), () => room(colors));
    items(things, () => [...blocks(skip), ...fixtures()]);
    marked(JSON.stringify([things, selection, group, draft, ghost, colors.accent]), () => [...marks(skip, colors.accent), ...ghostLight()]);
    light(JSON.stringify([on, size, pixelsRev]), () => {
      const [objects3d, parts] = lighting(g);
      lit = parts;
      return objects3d;
    });
    return lit;
  };
}

/** The size of a halo on the screen: pixels per metre in the iso view, and the depth scale of a perspective view. */
function sizeHalos(parts: GlowParts, camera: THREE.Camera): void {
  for (const points of parts.halos) {
    if (!(points.material instanceof THREE.PointsMaterial)) continue;
    const base: unknown = points.userData.size ?? points.material.size;
    points.userData.size = base;
    const metres = typeof base === "number" ? base : 0.1;
    const zoom = state.view.lens ? state.view.side.k : 1;
    points.material.size = camera instanceof THREE.PerspectiveCamera ? (zoom * metres) / Math.tan((camera.fov * Math.PI) / 360) : metres * state.view.scale;
  }
}

/** The renderer starts at the first call of `render`. `glow` gives the pixels of the lit view. */
/** `[x, y, width, height]` of the view. A camera takes the largest frame of its shape at the middle of the area. */
function frameOf(look: Look, width: number, height: number): [number, number, number, number] {
  const lens = lensOf(look);
  if (!lens) return [0, 0, width, height];
  const ratio = ratioOf(lens);
  const [w, h] = ratio > width / height ? [width, width / ratio] : [height * ratio, height];
  return [(width - w) / 2, (height - h) / 2, w, h];
}

/** Clear the area to black, then draw only inside `frame`. */
function inFrame(renderer: THREE.WebGLRenderer, frame: [number, number, number, number]): void {
  renderer.setScissorTest(false);
  renderer.setClearColor(0x000000);
  renderer.clear();
  renderer.setViewport(...frame);
  renderer.setScissor(...frame);
  renderer.setScissorTest(true);
}

export function space(host: HTMLElement, glow?: () => Glow): Space {
  const canvas = document.createElement("canvas");
  canvas.className = "stage-canvas stage-space";
  host.prepend(canvas);
  let renderer: THREE.WebGLRenderer | null = null;
  const scene = new THREE.Scene();
  const content = new THREE.Group();
  scene.add(content);
  const deep = new THREE.PerspectiveCamera(40, 1, 0.05, 100);
  const flat = new THREE.OrthographicCamera();
  const build = builder(content);
  const ray = new THREE.Raycaster();
  let size: Pt = [1, 1];
  let last: THREE.Camera = flat;
  return {
    canvas,
    render: (look, width, height, colors) => {
      renderer ??= new THREE.WebGLRenderer({ canvas, antialias: true });
      renderer.shadowMap.enabled = true;
      renderer.toneMapping = state.lit ? THREE.ACESFilmicToneMapping : THREE.NoToneMapping;
      if (renderer.getPixelRatio() !== (devicePixelRatio || 1)) renderer.setPixelRatio(devicePixelRatio || 1);
      if (width !== size[0] || height !== size[1]) renderer.setSize(width, height, false);
      size = [width, height];
      scene.background = color(colors.canvas);
      const g = glow?.();
      const lit = build(look, colors, g);
      const [x, y, w, h] = frameOf(look, width, height);
      const camera = aimLook(look, flat, deep, w, h);
      last = camera;
      if (lit && g) {
        paintGlow(g, lit);
        sizeHalos(lit, camera);
      }
      inFrame(renderer, [x, y, w, h]);
      renderer.render(scene, camera);
    },
    pick: ([sx, sy]) => {
      const ndc = (z: number): THREE.Vector3 => new THREE.Vector3((2 * sx) / size[0] - 1, 1 - (2 * sy) / size[1], z).unproject(last);
      const from = ndc(-1);
      ray.set(from, ndc(1).sub(from).normalize());
      const hit = ray.intersectObject(content, true).find((h) => typeof h.object.userData.block === "string");
      const id: unknown = hit?.object.userData.block;
      return typeof id === "string" ? id : null;
    },
    dispose: () => {
      free(content);
      renderer?.dispose();
    },
  };
}
