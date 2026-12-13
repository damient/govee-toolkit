// `/api/basic-scenes`: the server keeps the basic scenes, so every client shows the same list.

import { type Outcome, type Status, isStrings, readOutcome } from "./control.ts";
import { type MusicChange, readMusicChange } from "./music.ts";
import { type Player, readPlayer, running } from "./library.ts";
import { Failure, request, send } from "./http.ts";

/** What a light showed at the save. A light with no `on` did not answer: a play sends it nothing. */
export interface LightState {
  device: string;
  on?: boolean;
  brightness?: number;
  color?: string;
  kelvin?: number;
  /** One `#RRGGBB` per LED. */
  drawing?: string[];
  /** One `#RRGGBB` per zone. */
  zones?: { colors: string[]; gradient: boolean };
  /** A code of `GET /api/devices/{id}/scenes`, and its color choice. */
  scene?: string;
  hue?: number;
  music?: MusicChange;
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
  favorite?: boolean;
  lights: LightState[];
}

/** In characters. The server refuses a longer name. */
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
    optional(value, "scene", "string"),
    optional(value, "hue", "number"),
  ];
  if (!checks.every(Boolean)) return false;
  if ("music" in value && readMusicChange(value["music"]) === null) return false;
  const zones = value["zones"];
  if (zones !== undefined && !(isObject(zones) && isStrings(zones["colors"]) && typeof zones["gradient"] === "boolean")) return false;
  return !("drawing" in value) || isStrings(value["drawing"]);
}

function isScene(value: unknown): value is BasicScene {
  if (!isObject(value) || typeof value["id"] !== "string" || typeof value["name"] !== "string") return false;
  if (!["room", "track"].every((key) => optional(value, key, "string")) || !optional(value, "favorite", "boolean")) return false;
  const lights = value["lights"];
  return typeof value["repeat"] === "boolean" && Array.isArray(lights) && lights.every((light) => isLight(light));
}

let current: BasicScene[] = [];
const changes = new EventTarget();
let active: string | null = null;

function answer(body: unknown): BasicScene[] {
  const list = isObject(body) && Array.isArray(body["scenes"]) ? body["scenes"] : [];
  current = list.filter((item) => isScene(item));
  mark(isObject(body) && typeof body["active"] === "string" ? body["active"] : null);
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

/** `listener` runs after the active scene changes. Answer the function that stops it. */
export function onActiveScene(listener: () => void): () => void {
  changes.addEventListener("active", listener);
  return () => {
    changes.removeEventListener("active", listener);
  };
}

export function activeScene(): string | null {
  return active;
}

function mark(id: string | null): void {
  if (id === active) return;
  active = id;
  changes.dispatchEvent(new Event("active"));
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

export async function updateBasicScene(id: string, scene: Omit<BasicScene, "id">): Promise<void> {
  answer(await send(path(id), "PUT", JSON.stringify(scene)));
}

export async function deleteBasicScene(id: string): Promise<void> {
  answer(await send(path(id), "DELETE", ""));
}

/** The zones of `state`. A zone that no paint reached shows the solid color. `undefined` when one has no color. */
function zonesOf(state: Status): LightState["zones"] {
  if (state.zones === null) return undefined;
  const colors = state.zones.colors.map((color) => color ?? state.color);
  if (!colors.every((color) => color !== null)) return undefined;
  return { colors: colors.map((color) => color.toLowerCase()), gradient: state.zones.gradient };
}

/** The look of a light that plays it. A scene or a music effect plays on the light alone, so the color stays out. */
function lookOf(state: Status): Partial<LightState> {
  const zones = zonesOf(state);
  if (zones !== undefined) return { zones };
  if (state.scene !== null) return state.hue !== null && state.hue > 0 ? { scene: state.scene, hue: state.hue } : { scene: state.scene };
  if (state.music !== null) return { music: state.musicChange ?? { effect: state.music } };
  return {};
}

/** The state of a light for a save. `null` when the light does not answer. `drawing` is the drawing on the screen. */
export function stateOf(device: string, state: Status | null, drawing: string[] | null): LightState {
  if (state === null || state.on === null) return { device };
  const light: LightState = { device, on: state.on };
  if (state.brightness !== null) light.brightness = state.brightness;
  if (drawing !== null && drawing.length > 0) return { ...light, drawing };
  const look = lookOf(state);
  if (Object.keys(look).length > 0) return { ...light, ...look };
  if (state.kelvin !== null && state.kelvin > 0) light.kelvin = state.kelvin;
  else if (state.color !== null) light.color = state.color.toLowerCase();
  return light;
}

/** Clear the active scene: the player takes a track or a Stage scene from another card. */
export function clearActiveScene(): void {
  if (active === null) return;
  mark(null);
  send("/api/basic-scenes/active", "PUT", JSON.stringify({ id: null })).then(answer, () => null);
}

export interface Played {
  player: Player;
  failed: Outcome[];
  lights: LightState[];
}

export function holdsTrack(scene: BasicScene, player: Player | null): player is Player {
  return scene.track !== undefined && running(player) && player.track === scene.track && player.scene === null;
}

/** `scene` is the active one. A scene with music stops being active when its track stops. */
export function showsScene(scene: BasicScene, player: Player | null): boolean {
  return active === scene.id && (scene.track === undefined || holdsTrack(scene, player));
}

/**
 * The server plays the music of `scene` and sends its lights: `POST /api/basic-scenes/{id}/play`. When `scene` is
 * active and the player holds its track, the press pauses or resumes the track, and the lights keep their state.
 * `transition` runs the change over the transition of the settings. Pads sends it off.
 */
export async function pressBasicScene(scene: BasicScene, transition = true): Promise<Played> {
  // The card shows the scene as active at the click: the lights can take seconds.
  mark(scene.id);
  const body = await send(`${path(scene.id)}/play`, "POST", JSON.stringify({ transition }));
  const player = isObject(body) ? readPlayer(body["player"]) : null;
  if (!isObject(body) || player === null || !Array.isArray(body["devices"])) throw new Failure("unreadable");
  const outcomes = body["devices"].map((item) => readOutcome(item));
  const done = new Set(outcomes.filter((outcome) => outcome.ok).map((outcome) => outcome.id));
  return { player, failed: outcomes.filter((outcome) => !outcome.ok), lights: scene.lights.filter((light) => done.has(light.device)) };
}

export async function setFavorite(scene: BasicScene, favorite: boolean): Promise<void> {
  const { id, ...rest } = scene;
  await updateBasicScene(id, { ...rest, favorite });
}
