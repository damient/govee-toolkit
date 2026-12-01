// `/api/basic-scenes`: the server keeps the basic scenes, so every client shows the same list.

import { type Change, type Outcome, type Status, apply, isStrings, status } from "./control.ts";
import { type Player, playTrack, readState, stop } from "./library.ts";
import { request, send } from "./http.ts";

/** What a light showed at the save. A light with no `on` did not answer: a play sends it nothing. */
export interface LightState {
  device: string;
  on?: boolean;
  /** In the range of the light. */
  brightness?: number;
  /** `#RRGGBB`. */
  color?: string;
  kelvin?: number;
  /** One `#RRGGBB` per LED. */
  drawing?: string[];
}

export interface BasicScene {
  /** Empty until the server gives one. */
  id: string;
  name: string;
  /** The room that Home showed, or absent for every light. */
  room?: string;
  /** The track ID. The track plays alone, and the lights keep their state when it ends. */
  track?: string;
  /** The track starts again at its end. `false` without a track. */
  repeat: boolean;
  /** Home shows the scene. */
  favorite?: boolean;
  lights: LightState[];
}

/** The longest scene name, in characters. The server refuses a longer one. */
export const NAME_MAX = 64;

type Body = Record<string, unknown>;
const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null;
const optional = (body: Body, key: string, type: string): boolean => !(key in body) || typeof body[key] === type;

function isLight(value: unknown): value is LightState {
  if (!isObject(value) || typeof value["device"] !== "string") return false;
  const checks = [
    optional(value, "on", "boolean"),
    optional(value, "brightness", "number"),
    optional(value, "color", "string"),
    optional(value, "kelvin", "number"),
  ];
  return checks.every(Boolean) && (!("drawing" in value) || isStrings(value["drawing"]));
}

function isScene(value: unknown): value is BasicScene {
  if (!isObject(value) || typeof value["id"] !== "string" || typeof value["name"] !== "string") return false;
  if (!["room", "track"].every((key) => optional(value, key, "string")) || !optional(value, "favorite", "boolean")) return false;
  const lights = value["lights"];
  return typeof value["repeat"] === "boolean" && Array.isArray(lights) && lights.every((light) => isLight(light));
}

let current: BasicScene[] = [];
const changes = new EventTarget();

function answer(body: unknown): BasicScene[] {
  const list = isObject(body) && Array.isArray(body["scenes"]) ? body["scenes"] : [];
  current = list.filter((item) => isScene(item));
  changes.dispatchEvent(new Event("scenes"));
  return current;
}

/** `listener` runs after each read or write of the list. Answer the function that stops it. */
export function onBasicScenes(listener: () => void): () => void {
  changes.addEventListener("scenes", listener);
  return () => {
    changes.removeEventListener("scenes", listener);
  };
}

export function basicScenes(): readonly BasicScene[] {
  return current;
}

export async function loadBasicScenes(): Promise<BasicScene[]> {
  return answer(await request("/api/basic-scenes"));
}

const path = (id: string): string => `/api/basic-scenes/${encodeURIComponent(id)}`;

/** The server adds `scene`, so a list that another client changed stays whole. */
export async function addBasicScene(scene: Omit<BasicScene, "id">): Promise<void> {
  answer(await send("/api/basic-scenes", "POST", JSON.stringify(scene)));
}

/** `scene` replaces the scene `id` at its position. */
export async function updateBasicScene(id: string, scene: Omit<BasicScene, "id">): Promise<void> {
  answer(await send(path(id), "PUT", JSON.stringify(scene)));
}

export async function deleteBasicScene(id: string): Promise<void> {
  answer(await request(path(id), { method: "DELETE" }));
}

/** The state of a light for a save. `null` when the light does not answer. `drawing` is the drawing on the screen. */
export function stateOf(device: string, state: Status | null, drawing: string[] | null): LightState {
  if (state === null || state.on === null) return { device };
  const light: LightState = { device, on: state.on };
  if (state.brightness !== null) light.brightness = state.brightness;
  if (state.kelvin !== null && state.kelvin > 0) light.kelvin = state.kelvin;
  else if (state.color !== null) light.color = state.color.toLowerCase();
  if (drawing !== null && drawing.length > 0) light.drawing = drawing;
  return light;
}

/** The change that puts `light` back. `null` for a light that did not answer at the save. */
function changeOf(light: LightState): Change | null {
  if (light.on === undefined) return null;
  if (!light.on) return { power: false };
  const change: Change = { power: true };
  if (light.brightness !== undefined) change.brightness = light.brightness;
  if (light.drawing !== undefined) change.draw = light.drawing;
  else if (light.kelvin !== undefined) change.kelvin = light.kelvin;
  else if (light.color !== undefined) change.color = light.color;
  return change;
}

/**
 * Send each light its state. A light that does not answer now gets nothing. Answer the outcome
 * of each light that got its state.
 */
async function applyLights(scene: BasicScene): Promise<Outcome[]> {
  const sent = await Promise.all(
    scene.lights.map(async (light) => {
      const change = changeOf(light);
      if (change === null) return [];
      const now = await status(light.device).catch(() => null);
      return now === null ? [] : apply([light.device], change);
    }),
  );
  return sent.flat();
}

/** Stop what the player plays: a Stage scene would paint over the lights. */
async function halt(): Promise<Player> {
  const state = await readState();
  return state.state === "playing" || state.state === "paused" ? stop() : state;
}

/**
 * Start the track, then send each light its state. The music goes first: a load stops the old
 * session, which puts its bulbs back. Answer the player and the lights that failed.
 */
export async function playBasicScene(scene: BasicScene): Promise<{ player: Player; failed: Outcome[] }> {
  const player = scene.track === undefined ? await halt() : await playTrack(scene.track, scene.repeat);
  const outcomes = await applyLights(scene);
  return { player, failed: outcomes.filter((outcome) => !outcome.ok) };
}

/** Add `scene` to the favorites of Home, or take it out. */
export async function setFavorite(scene: BasicScene, favorite: boolean): Promise<void> {
  const { id, ...rest } = scene;
  await updateBasicScene(id, { ...rest, favorite });
}
