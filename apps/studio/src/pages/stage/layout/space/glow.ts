// The pixels of the lit view and the light that they throw on the room.
// The pixels of a light share one power. They throw it from a few sources along the light, which cast shadows.

import * as THREE from "three";
import type { Pixel, Vec3 } from "../../../../core/stage.ts";
import { state } from "../model.ts";
import { fronts } from "../angles.ts";

/** The pixels of the room and their last frame. */
export interface Glow {
  pixels: Pixel[];
  rgb: Uint8Array | null;
}

/** A pixel below this level is off: it throws no light. */
export const DARK = 6;
/** The length of a light that one source stands for, in metres. A longer strip gets more sources. */
const REACH = 0.75;
/** More sources make each frame slower, and each one that casts a shadow takes a texture unit. */
const MAX_SOURCES = 24;
const MAX_SHADOWS = 4;
/** The candela of a whole light at full level. */
const POWER = 2.5;
/** The size of the glow around a pixel, in metres. */
const HALO = { pixel: 0.09, bulb: 0.3 };

interface Source {
  light: THREE.PointLight | THREE.SpotLight;
  members: number[];
  /** The share of the power of its light. */
  share: number;
}

export interface GlowParts {
  dots: THREE.InstancedMesh;
  halos: THREE.Points[];
  sources: Source[];
}


/** Consecutive pixels of one light, at most `REACH` apart. */
function runs(pixels: Pixel[]): number[][] {
  const out: number[][] = [];
  let run: number[] = [];
  for (const [i, p] of pixels.entries()) {
    const first = pixels[run[0] ?? -1];
    if (first && (first.light !== p.light || Math.hypot(p.pos[0] - first.pos[0], p.pos[1] - first.pos[1], p.pos[2] - first.pos[2]) > REACH)) {
      out.push(run);
      run = [];
    }
    run.push(i);
  }
  if (run.length > 0) out.push(run);
  return out;
}

/** A pixel of a chain of flood lights sits at the joint of its light: it shines ahead, as a spot. */
function frontOf(p: Pixel): Vec3 | null {
  const l = state.lights.find((q) => q.device === p.light);
  if (!l?.path || !l.facings) return null;
  const k = l.path.findIndex((j) => Math.hypot(j[0] - p.pos[0], j[1] - p.pos[1], j[2] - p.pos[2]) < 1e-6);
  return k < 0 ? null : (fronts(l.path, l.facings, state.size)[k] ?? null);
}

function source(pixels: Pixel[], members: number[], count: number, shadow: boolean): Source {
  const at = members.reduce((s, i) => s.add(new THREE.Vector3(...(pixels[i]?.pos ?? [0, 0, 0]))), new THREE.Vector3()).divideScalar(members.length);
  const first = pixels[members[0] ?? 0];
  const front = first ? frontOf(first) : null;
  const light = front ? new THREE.SpotLight(0xffffff, 0, 0, Math.PI / 3, 0.6, 2) : new THREE.PointLight(0xffffff, 0, 0, 2);
  light.position.copy(at);
  if (light instanceof THREE.SpotLight && front) light.target.position.copy(at.clone().add(new THREE.Vector3(...front)));
  light.castShadow = shadow;
  light.shadow.mapSize.set(256, 256);
  light.shadow.bias = -0.002;
  return { light, members, share: members.length / count };
}

function halo(pixels: Pixel[], kind: "pixel" | "bulb", sprite: THREE.Texture): THREE.Points {
  const chosen = pixels.filter((p) => (kind === "bulb") === (p.kind === "bulb"));
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(chosen.flatMap((p) => p.pos), 3));
  geometry.setAttribute("color", new THREE.Float32BufferAttribute(new Float32Array(chosen.length * 3), 3));
  const material = new THREE.PointsMaterial({ size: HALO[kind], map: sprite, vertexColors: true, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending });
  const points = new THREE.Points(geometry, material);
  points.userData.indices = pixels.flatMap((p, i) => ((kind === "bulb") === (p.kind === "bulb") ? [i] : []));
  return points;
}

/** A soft round spot, white in the middle. */
function spot(): THREE.Texture {
  const canvas = new OffscreenCanvas(64, 64);
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const g = ctx.createRadialGradient(32, 32, 0, 32, 32, 32);
    g.addColorStop(0, "rgba(255,255,255,1)");
    g.addColorStop(0.35, "rgba(255,255,255,0.8)");
    g.addColorStop(1, "rgba(255,255,255,0)");
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, 64, 64);
  }
  return new THREE.CanvasTexture(canvas);
}

const SPRITE = spot();

export function glowParts(pixels: Pixel[]): GlowParts {
  // A pixel emits its color: the tone mapping of the room must not darken it.
  const dots = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 12, 8), new THREE.MeshBasicMaterial({ toneMapped: false }), Math.max(1, pixels.length));
  dots.count = pixels.length;
  const m = new THREE.Matrix4();
  for (const [i, p] of pixels.entries()) {
    const r = p.kind === "bulb" ? 0.05 : 0.02;
    dots.setMatrixAt(i, m.makeScale(r, r, r).setPosition(...p.pos));
  }
  const count = new Map<string, number>();
  for (const p of pixels) count.set(p.light, (count.get(p.light) ?? 0) + 1);
  const sources = runs(pixels)
    .slice(0, MAX_SOURCES)
    .map((members, k) => source(pixels, members, count.get(pixels[members[0] ?? 0]?.light ?? "") ?? 1, k < MAX_SHADOWS));
  return { dots, halos: [halo(pixels, "pixel", SPRITE), halo(pixels, "bulb", SPRITE)], sources };
}

/** The objects that `glowParts` gives, for the scene. */
export const glowObjects = (parts: GlowParts): THREE.Object3D[] => [parts.dots, ...parts.halos, ...parts.sources.flatMap((s) => (s.light instanceof THREE.SpotLight ? [s.light, s.light.target] : [s.light]))];

/** A frame of colors, 3 bytes per pixel. */
export function paintGlow(glow: Glow, parts: GlowParts): void {
  const { pixels, rgb } = glow;
  const c = new THREE.Color();
  for (let i = 0; i < pixels.length; i += 1) {
    const [r = 0, g = 0, b = 0] = rgb ? rgb.subarray(i * 3, i * 3 + 3) : [];
    const top = Math.max(r, g, b);
    // A lit pixel shows the hue that it sends at full brightness: the halo and the sources carry the level. A pixel that is off shows black.
    const k = top < DARK ? 0 : 1 / top;
    parts.dots.setColorAt(i, c.setRGB(r * k, g * k, b * k, THREE.SRGBColorSpace));
  }
  if (parts.dots.instanceColor) parts.dots.instanceColor.needsUpdate = true;
  for (const points of parts.halos) {
    const indices: unknown = points.userData.indices;
    const colors = points.geometry.getAttribute("color");
    if (!Array.isArray(indices) || !(colors instanceof THREE.BufferAttribute)) continue;
    for (const [k, i] of indices.entries()) {
      const n = typeof i === "number" ? i : 0;
      colors.setXYZ(k, (rgb?.[n * 3] ?? 0) / 255, (rgb?.[n * 3 + 1] ?? 0) / 255, (rgb?.[n * 3 + 2] ?? 0) / 255);
    }
    colors.needsUpdate = true;
  }
  for (const { light, members, share } of parts.sources) {
    let [r, g, b] = [0, 0, 0];
    for (const i of members) {
      r += rgb?.[i * 3] ?? 0;
      g += rgb?.[i * 3 + 1] ?? 0;
      b += rgb?.[i * 3 + 2] ?? 0;
    }
    const top = Math.max(r, g, b);
    light.intensity = (top / members.length / 255) * POWER * share;
    if (top > 0) light.color.setRGB(r / top, g / top, b / top, THREE.SRGBColorSpace);
  }
}
