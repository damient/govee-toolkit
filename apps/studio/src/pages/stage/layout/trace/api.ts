// The routes of the trace (`/api/trace/*`). The server lights the strip as a rainbow, finds it on a photo, and gives its
// shape in room metres from the pose of the photo.

import type { Vec3 } from "../../../../core/stage.ts";
import { CLIENT, Failure, request, send } from "../../../../core/http.ts";

/** A spot on a photo: pixels from the top left corner, and the place along the light, 0 at the controller to 1. */
export type Mark = [number, number, number];

/** A point of the room and its place on the photo, in pixels. */
export interface Anchor {
  room: Vec3;
  px: [number, number];
}

export interface Detected {
  spots: Mark[];
  /** Pixels. */
  size: [number, number];
}

/** The pose of the photo in the room: the eye, the axes of the photo and the focal length in pixels. */
export interface Seen {
  eye: Vec3;
  right: Vec3;
  down: Vec3;
  forward: Vec3;
  focal: number;
}

export interface Solved {
  /** Empty when too few LEDs meet the room. */
  path: Vec3[];
  camera: Seen;
  /** The mean distance on the photo between the anchors and their room points, in pixels. */
  error: number;
  /** The LEDs on the photo, in their order along the light. */
  leds: Mark[];
  /** The focal length of the fit, as a 35 mm equivalent: from 6 anchors, the fit finds it. */
  focal: number;
}

export interface SolveInput {
  spots: Mark[];
  size: [number, number];
  focal_35mm: number;
  camera: { eye: Vec3; forward: Vec3 };
  anchors: Anchor[];
  room: { size: Vec3; outdoor: boolean; blocks: { position: Vec3; size: Vec3 }[] };
  leds?: number;
}

type Bag = Record<string, unknown>;
const isBag = (v: unknown): v is Bag => typeof v === "object" && v !== null && !Array.isArray(v);
const isNumber = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const isTriple = (v: unknown): v is [number, number, number] => Array.isArray(v) && v.length === 3 && v.every((x) => isNumber(x));
const isSize = (v: unknown): v is [number, number] => Array.isArray(v) && v.length === 2 && v.every((x) => isNumber(x));
const triples = (v: unknown): [number, number, number][] => {
  if (!Array.isArray(v) || !v.every((x) => isTriple(x))) throw new Failure("unreadable");
  return v;
};

function seen(v: unknown): Seen {
  if (!isBag(v) || !isTriple(v.eye) || !isTriple(v.right) || !isTriple(v.down) || !isTriple(v.forward) || !isNumber(v.focal)) throw new Failure("unreadable");
  return { eye: v.eye, right: v.right, down: v.down, forward: v.forward, focal: v.focal };
}

export interface Lit {
  /** The count of hues on the light. */
  zones: number;
  /** The count of LEDs of the unit, when the catalog knows it. */
  leds: number | null;
}

/** Lights `device` as a rainbow, with a white LED every `every` LEDs (0: none). */
export async function lightUp(device: string, every: number): Promise<Lit> {
  const body = await send("/api/trace/light", "POST", JSON.stringify({ device, every }));
  if (!isBag(body) || !isNumber(body.zones) || body.zones < 1) throw new Failure("unreadable");
  return { zones: body.zones, leds: isNumber(body.leds) ? body.leds : null };
}

/** Puts the light back as it was. A failure stays silent: the server lets the light go after 10 minutes. `keepalive` lets the request outlive the page. */
export async function lightOff(keepalive = false): Promise<void> {
  try {
    await request("/api/trace/light", { method: "DELETE", keepalive, headers: { "X-Studio-Client": CLIENT } });
  } catch {
    // An answer with no body reads as an error here: 204 is the normal answer.
  }
}

interface Tuning {
  value_min: number;
  saturation_min: number;
  zones: number;
}

export async function detect(photo: Blob, params: Tuning): Promise<Detected> {
  const form = new FormData();
  form.append("photo", photo, "photo.jpg");
  form.append("params", JSON.stringify(params));
  // No `Content-Type`: the browser writes the boundary of the form.
  const body = await request("/api/trace/detect", { method: "POST", body: form, headers: { "X-Studio-Client": CLIENT } });
  if (!isBag(body) || !isSize(body.size)) throw new Failure("unreadable");
  return { spots: triples(body.spots), size: body.size };
}

export async function solve(input: SolveInput): Promise<Solved> {
  const body = await send("/api/trace/solve", "POST", JSON.stringify(input));
  if (!isBag(body) || !isNumber(body.error_px) || !isNumber(body.focal_35mm)) throw new Failure("unreadable");
  return { path: triples(body.path), camera: seen(body.camera), error: body.error_px, leds: triples(body.leds), focal: body.focal_35mm };
}
