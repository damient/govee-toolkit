// The routes of the trace (`/api/trace/*`). The server lights the strip as a rainbow with white marks, and fits the pose
// of the photo from the corners that the user places.

import type { Vec3 } from "../../../../core/stage.ts";
import { CLIENT, Failure, request, send } from "../../../../core/http.ts";

/** A point of the room and its place on the photo, in pixels. */
export interface Anchor {
  room: Vec3;
  px: [number, number];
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
  camera: Seen;
  /** The focal length of the fit, as a 35 mm equivalent: from 6 anchors, the fit finds it. */
  focal: number;
}

export interface SolveInput {
  /** Pixels. */
  size: [number, number];
  focal_35mm: number;
  camera: { eye: Vec3; forward: Vec3 };
  anchors: Anchor[];
}

type Bag = Record<string, unknown>;
const isBag = (v: unknown): v is Bag => typeof v === "object" && v !== null && !Array.isArray(v);
const isNumber = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const isTriple = (v: unknown): v is [number, number, number] => Array.isArray(v) && v.length === 3 && v.every((x) => isNumber(x));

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

/** The hue count that `lightUp` paints first, from the catalog, without the light: for a photo taken earlier. */
export async function scaleOf(device: string): Promise<number> {
  const body = await request(`/api/trace/scale?device=${encodeURIComponent(device)}`);
  if (!isBag(body) || !isNumber(body.zones) || body.zones < 1) throw new Failure("unreadable");
  return body.zones;
}

/** Puts the light back as it was. A failure stays silent: the server lets the light go after 10 minutes. `keepalive` lets the request outlive the page. */
export async function lightOff(keepalive = false): Promise<void> {
  try {
    await request("/api/trace/light", { method: "DELETE", keepalive, headers: { "X-Studio-Client": CLIENT } });
  } catch {
    // An answer with no body reads as an error here: 204 is the normal answer.
  }
}

export async function solve(input: SolveInput): Promise<Solved> {
  const body = await send("/api/trace/solve", "POST", JSON.stringify(input));
  if (!isBag(body) || !isNumber(body.focal_35mm)) throw new Failure("unreadable");
  return { camera: seen(body.camera), focal: body.focal_35mm };
}
