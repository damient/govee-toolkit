// `/api/basic-scenes`: the server keeps the basic scenes, so every client shows the same list.

import { type Change, type Outcome, type Status, apply, isStrings } from "./control.ts";
import { reachableIds } from "./api.ts";
import { type MusicChange, readMusicChange } from "./music.ts";
import { type Player, lift, pause, play, playTrack, readState, roomTarget, running, stop, targetOf } from "./library.ts";
import { request, send } from "./http.ts";
import { programShows } from "./autopilot.ts";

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

function changeOf(light: LightState): Change | null {
  if (light.on === undefined) return null;
  if (!light.on) return { power: false };
  const change: Change = { power: true };
  if (light.brightness !== undefined) change.brightness = light.brightness;
  if (light.drawing !== undefined) change.draw = light.drawing;
  else if (light.zones !== undefined) Object.assign(change, { segment: { colors: light.zones.colors }, gradient: light.zones.gradient });
  else if (light.scene !== undefined) Object.assign(change, light.hue === undefined ? { scene: light.scene } : { scene: light.scene, hue: light.hue });
  else if (light.music !== undefined) change.music = light.music;
  else if (light.kelvin !== undefined) change.kelvin = light.kelvin;
  else if (light.color !== undefined) change.color = light.color;
  return change;
}

/** A light that the server does not reach gets nothing. The lights that take one change share one request. */
async function applyLights(scene: BasicScene, transition: boolean): Promise<Outcome[]> {
  const reached = new Set(await reachableIds(scene.lights.map((light) => light.device)));
  const groups = new Map<string, { change: Change; ids: string[] }>();
  for (const light of scene.lights) {
    const change = changeOf(light);
    if (change === null || !reached.has(light.device)) continue;
    const key = JSON.stringify(change);
    const group = groups.get(key) ?? { change, ids: [] };
    group.ids.push(light.device);
    groups.set(key, group);
  }
  const sent = await Promise.all([...groups.values()].map((group) => apply(group.ids, group.change, transition, `basic:${scene.id}`)));
  return sent.flat();
}

/** Mark `id` at once, then tell the server. A failed write keeps the mark of this page. */
function activate(id: string): void {
  mark(id);
  send("/api/basic-scenes/active", "PUT", JSON.stringify({ id })).then(answer, () => null);
}

/** Clear the active scene: the player takes a track or a Stage scene from another card. */
export function clearActiveScene(): void {
  if (active === null) return;
  mark(null);
  send("/api/basic-scenes/active", "PUT", JSON.stringify({ id: null })).then(answer, () => null);
}

/**
 * Stop a Stage scene, which would paint over the lights. A track that plays alone, or under the scene, goes on. The
 * show of an Autopilot program goes on: the lights of the scene leave it.
 */
async function halt(state: Player): Promise<Player> {
  const show = state.under !== null || (running(state) && state.scene !== null);
  if (!show || (await programShows())) return state;
  return state.under === null ? stop(targetOf(state)) : lift(targetOf(state));
}

/** When the player already holds `track` alone, keep its position: a scene with no track left it there. */
function keepTrack(track: string, repeat: boolean, now: Player): Promise<Player> {
  const target = targetOf(now);
  if (now.track !== track || now.scene !== null || now.under !== null) return playTrack(track, repeat, false, target);
  if (now.state === "playing") return Promise.resolve(now);
  return now.state === "paused" ? play(target) : playTrack(track, repeat, false, target);
}

export interface Played {
  player: Player;
  failed: Outcome[];
  lights: LightState[];
}

/** The music goes first: a load stops the old session, which puts its bulbs back. */
async function playBasicScene(scene: BasicScene, now: Player, transition: boolean): Promise<Played> {
  // The card shows the scene as active at the click: the lights can take seconds.
  activate(scene.id);
  const player = scene.track === undefined ? await halt(now) : await keepTrack(scene.track, scene.repeat, now);
  const outcomes = await applyLights(scene, transition);
  const done = new Set(outcomes.filter((outcome) => outcome.ok).map((outcome) => outcome.id));
  return { player, failed: outcomes.filter((outcome) => !outcome.ok), lights: scene.lights.filter((light) => done.has(light.device)) };
}

export function holdsTrack(scene: BasicScene, player: Player | null): player is Player {
  return scene.track !== undefined && running(player) && player.track === scene.track && player.scene === null;
}

/** `scene` is the active one. A scene with music stops being active when its track stops. */
export function showsScene(scene: BasicScene, player: Player | null): boolean {
  return active === scene.id && (scene.track === undefined || holdsTrack(scene, player));
}

/**
 * When `scene` is active and the player holds its track, pause or resume the track: the lights keep their state.
 * `transition` runs the change over the transition of the settings. Pads sends it off.
 */
export async function pressBasicScene(scene: BasicScene, transition = true): Promise<Played> {
  const now = await readState(roomTarget(scene.room));
  const target = targetOf(now);
  if (active === scene.id && scene.track !== undefined && now.track === scene.track && now.scene === null) {
    if (now.state === "playing") return { player: await pause(target), failed: [], lights: [] };
    if (now.state === "paused") return { player: await play(target), failed: [], lights: [] };
  }
  return playBasicScene(scene, now, transition);
}

export async function setFavorite(scene: BasicScene, favorite: boolean): Promise<void> {
  const { id, ...rest } = scene;
  await updateBasicScene(id, { ...rest, favorite });
}
