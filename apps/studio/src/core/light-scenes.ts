import { Failure, request } from "./http.ts";
import { devicePath } from "./api.ts";
import { readText, writeLocal } from "./prefs.ts";

/** A color choice of a scene: `Change.hue`, and the palette that it gives, as `"#rrggbb"`. */
export interface SceneTone {
  hue: number;
  colors: string[];
}

/** A scene of the library of the model, that the light plays. `tones` is empty for a scene with no color choice. */
export interface LightScene {
  name: string;
  category: string;
  code: number;
  tones: SceneTone[];
}

function asTone(value: unknown): SceneTone | null {
  if (typeof value !== "object" || value === null) return null;
  if (!("hue" in value) || typeof value.hue !== "number") return null;
  if (!("colors" in value) || !Array.isArray(value.colors)) return null;
  const colors = value.colors.filter((color: unknown): color is string => typeof color === "string");
  return { hue: value.hue, colors };
}

function asScene(value: unknown): LightScene | null {
  if (typeof value !== "object" || value === null) return null;
  if (!("name" in value) || typeof value.name !== "string") return null;
  if (!("category" in value) || typeof value.category !== "string") return null;
  if (!("code" in value) || typeof value.code !== "number") return null;
  const tones = "tones" in value && Array.isArray(value.tones) ? value.tones.flatMap((item: unknown) => asTone(item) ?? []) : [];
  return { name: value.name, category: value.category, code: value.code, tones };
}

const listOf = (value: unknown): LightScene[] => (Array.isArray(value) ? value.flatMap((item: unknown) => asScene(item) ?? []) : []);

/** The parsed copy of the browser storage: a timeline reads it for each cue at each draw. */
const kept = new Map<string, LightScene[] | null>();

/**
 * The list that `lightScenes` last read for the light `id`, kept in the browser, or `null`. A page shows it at once:
 * the first requests after a load can wait seconds behind the reads of the lights that do not answer.
 */
export function keptScenes(id: string): LightScene[] | null {
  if (kept.has(id)) return kept.get(id) ?? null;
  const text = readText(`scenes.${id}`);
  let scenes: LightScene[] | null = null;
  try {
    if (text !== null) scenes = listOf(JSON.parse(text));
  } catch {
    scenes = null;
  }
  kept.set(id, scenes);
  return scenes;
}

/** `GET /api/devices/{id}/scenes`. The server keeps the library in a cache, and an empty list is an answer. */
export async function lightScenes(id: string): Promise<LightScene[]> {
  const body = await request(devicePath(id, "scenes"));
  if (typeof body !== "object" || body === null || !("scenes" in body) || !Array.isArray(body.scenes)) {
    throw new Failure("unreadable");
  }
  const scenes = listOf(body.scenes);
  writeLocal(`scenes.${id}`, JSON.stringify(scenes));
  kept.set(id, scenes);
  return scenes;
}

/** `GET /api/devices/{id}/scenes/{code}/icon`. `null` for a scene that is not a code. The answer is 404 for a scene with no icon. */
export function sceneIcon(id: string, code: string): string | null {
  return /^\d{1,5}$/u.test(code) ? devicePath(id, `scenes/${code}/icon`) : null;
}
