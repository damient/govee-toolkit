// The one renderer of the room: the iso view of the editor, a side of the room, or the view of a camera block.

import * as THREE from "three";
import type { Pixel } from "../../../../core/stage.ts";
import { type Look, type Pt, state } from "../model.ts";
import { type Colors, blocks, free, room } from "./build.ts";
import { fixtures } from "./fixtures.ts";
import { type Glow, type GlowParts, glowObjects, glowParts, paintGlow } from "./glow.ts";
import { aimCamera, aimIso, aimSide, isSide } from "./aim.ts";
import { color } from "./tone.ts";

export type { Glow } from "./glow.ts";

export interface Space {
  canvas: HTMLCanvasElement;
  render: (look: Look, width: number, height: number, colors: Colors & { canvas: string }) => void;
  /** The block in front at a point of the iso view, from its last frame. */
  pick: (s: Pt) => string | null;
  dispose: () => void;
}

/** The light of the room in the lit view, before the pixels add theirs. */
const DUSK = 0.15;

type Builder = (look: Look, colors: Colors, g: Glow | undefined) => GlowParts | null;

/** Fills `content` again when the room, the look or the pixels change. Answers the pixels of the lit view. */
function builder(content: THREE.Group): Builder {
  let built = "";
  let lit: GlowParts | null = null;
  let litPixels: Pixel[] | null = null;
  return (look, colors, g) => {
    const skip = look.startsWith("camera:") ? look.slice(7) : null;
    const { size, outdoor, objects, lights, lit: on, selection, draft, ghost } = state;
    const key = JSON.stringify([size, outdoor, objects, lights, on, selection, draft, ghost, skip, colors]);
    if (key === built && litPixels === (g?.pixels ?? null)) return lit;
    built = key;
    litPixels = g?.pixels ?? null;
    free(content);
    lit = null;
    content.add(...room(colors), ...blocks(skip, colors.accent), ...fixtures());
    if (state.lit) {
      // A dim light from above gives the walls and the floor a shade of their own before the pixels light them.
      const dusk = new THREE.HemisphereLight(0xc8_cc_ff, 0x20_20_28, DUSK);
      dusk.position.set(0, 0, 1);
      content.add(dusk);
      if (g) {
        lit = glowParts(g.pixels);
        content.add(...glowObjects(lit));
      }
      return lit;
    }
    const sun = new THREE.DirectionalLight(0xffffff, 0.6);
    sun.position.set(size[0] * 0.3, -size[1], size[2] * 3);
    const sky = new THREE.HemisphereLight(0xffffff, 0x44_44_50, 0.8);
    sky.position.set(0, 0, 1);
    content.add(sky, sun);
    return null;
  };
}

/** The size of a halo on the screen: pixels per metre in the iso view, and the depth scale of a perspective view. */
function sizeHalos(parts: GlowParts, camera: THREE.Camera): void {
  for (const points of parts.halos) {
    if (!(points.material instanceof THREE.PointsMaterial)) continue;
    const base: unknown = points.userData.size ?? points.material.size;
    points.userData.size = base;
    const metres = typeof base === "number" ? base : 0.1;
    points.material.size = camera instanceof THREE.PerspectiveCamera ? metres / Math.tan((camera.fov * Math.PI) / 360) : metres * state.view.scale;
  }
}

/** The renderer starts at the first call of `render`. `glow` gives the pixels of the lit view. */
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
  return {
    canvas,
    render: (look, width, height, colors) => {
      renderer ??= new THREE.WebGLRenderer({ canvas, antialias: true });
      renderer.shadowMap.enabled = true;
      renderer.toneMapping = state.lit ? THREE.ACESFilmicToneMapping : THREE.NoToneMapping;
      renderer.setPixelRatio(devicePixelRatio || 1);
      renderer.setSize(width, height, false);
      size = [width, height];
      scene.background = color(colors.canvas);
      const g = glow?.();
      const lit = build(look, colors, g);
      const camera = look === "iso" ? flat : deep;
      if (look === "iso") aimIso(flat, state.view, width, height);
      else if (isSide(look)) aimSide(deep, look, width / height);
      else aimCamera(deep, look.slice(7), width / height);
      if (lit && g) {
        paintGlow(g, lit);
        sizeHalos(lit, camera);
      }
      renderer.render(scene, camera);
    },
    pick: ([sx, sy]) => {
      const ndc = (z: number): THREE.Vector3 => new THREE.Vector3((2 * sx) / size[0] - 1, 1 - (2 * sy) / size[1], z).unproject(flat);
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
