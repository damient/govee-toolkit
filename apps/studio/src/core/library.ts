import { CLIENT, Failure, request, send } from "./http.ts";
import type { Library } from "./stage-types.ts";
import { readLibrary } from "./stage-read.ts";

export type { Library, Module, SceneRef, Track } from "./stage-types.ts";

/** `empty`: nothing is loaded. `stopped`: a scene is loaded and at rest. */
export type PlayState = "empty" | "stopped" | "playing" | "paused";

/** The player plays or pauses. A stop leaves the scene loaded, and the scene is over. */
export const running = (player: Player | null): player is Player => player?.state === "playing" || player?.state === "paused";

export interface Fault {
  /** The device ID, or `null` for a fault of the player. */
  light: string | null;
  /** `<module id>/<effect id>`, or `null` for a fault of a light or of the player. */
  effect: string | null;
  error: string;
}

export interface Player {
  state: PlayState;
  /** Seconds from the start of the audio. */
  t: number;
  /** Seconds, or `null` when nothing is loaded. */
  duration: number | null;
  track: string | null;
  scene: string | null;
  /** The track that plays alone under a scene with no track. */
  under: string | null;
  faults: Fault[];
  /** `output.lights`: off keeps the preview and sends nothing to the lights. */
  lights: boolean;
  /** The audio output of this player. `null` is the default output. */
  device: string | null;
  /** The room of the loaded scene. */
  room: string | null;
  /** `performance.now()` when the client read `t`. */
  at: number;
}

type Body = Record<string, unknown>;

const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null && !Array.isArray(value);
const text = (body: Body, key: string): string | null => (typeof body[key] === "string" ? body[key] : null);
const list = (body: Body, key: string): unknown[] | null => (Array.isArray(body[key]) ? body[key] : null);

function need<T>(value: T | null): T {
  if (value === null) throw new Failure("unreadable");
  return value;
}

export async function library(): Promise<Library> {
  return readLibrary(await request("/api/library"));
}

let reading: Promise<Library> | null = null;

/**
 * The library, with one request for all the views that read it at the same time: a `changed` event makes the bar,
 * the favorites and the open page read it together. Call `library` after a write: a read that started before the write
 * can be in flight.
 */
export function sharedLibrary(): Promise<Library> {
  reading ??= library().finally(() => {
    reading = null;
  });
  return reading;
}

const STATES: readonly string[] = ["empty", "stopped", "playing", "paused"] satisfies PlayState[];
const isState = (value: unknown): value is PlayState => typeof value === "string" && STATES.includes(value);

function readFault(value: unknown): Fault {
  if (!isObject(value)) return { light: null, effect: null, error: String(value) };
  return { light: text(value, "light"), effect: text(value, "effect"), error: text(value, "error") ?? "" };
}

export function readPlayer(body: unknown): Player | null {
  if (!isObject(body) || !isState(body["state"])) return null;
  return {
    state: body["state"],
    t: typeof body["t"] === "number" ? body["t"] : 0,
    duration: typeof body["duration"] === "number" ? body["duration"] : null,
    track: text(body, "track"),
    scene: text(body, "scene"),
    under: text(body, "under"),
    faults: (list(body, "faults") ?? []).map((item) => readFault(item)),
    lights: !(isObject(body["output"]) && body["output"]["lights"] === false),
    device: text(body, "device"),
    room: text(body, "room"),
    at: performance.now(),
  };
}

export function timeOf(player: Player): number {
  return player.state === "playing" ? player.t + (performance.now() - player.at) / 1000 : player.t;
}

/** The player that a request names: the player of the output of a room, or of an output. No target: the default output. */
export type Target = { room: string } | { device: string } | undefined;

/** The query of `target`, with its `?`, or an empty string. */
export function query(target: Target): string {
  if (target === undefined) return "";
  return "room" in target ? `?room=${encodeURIComponent(target.room)}` : `?device=${encodeURIComponent(target.device)}`;
}

/** The target of the player that `state` describes. */
export const targetOf = (state: Player): Target => (state.device === null ? undefined : { device: state.device });

/** The player of `room`, or the default player for `undefined`. */
export const roomTarget = (room: string | undefined): Target => (room === undefined ? undefined : { room });

export async function readState(target?: Target): Promise<Player> {
  const state = readPlayer(await request(`/api/player${query(target)}`));
  if (state === null) throw new Failure("unreadable");
  return state;
}

/** `GET /api/players`: the state of each player, the default output first. */
export async function readPlayers(): Promise<Player[]> {
  const body = await request("/api/players");
  const all = isObject(body) ? list(body, "players") : null;
  return need(all)
    .map((item) => readPlayer(item))
    .filter((item) => item !== null);
}

async function command(action: string, body: object = {}, target?: Target): Promise<Player> {
  return readPlayer(await send(`/api/player/${action}${query(target)}`, "POST", JSON.stringify(body))) ?? readState(target);
}

export const play = (target?: Target): Promise<Player> => command("play", {}, target);
export const pause = (target?: Target): Promise<Player> => command("pause", {}, target);
export const stop = (target?: Target): Promise<Player> => command("stop", {}, target);
/** Stop the scene and keep the track under it. With no track under the scene, the same as `stop`. */
export const lift = (target?: Target): Promise<Player> => command("lift", {}, target);
/** `t` is in seconds, from 0 to the duration. Out of range is an error. */
export const seek = (t: number, target?: Target): Promise<Player> => command("seek", { t }, target);

/**
 * The player reads the files and opens no stream yet. `mix` puts a scene with no track over a track that plays alone.
 * The server loads a scene in the player of its room.
 */
export function loadScene(track: string | null, scene: string, mix = false): Promise<Player> {
  return command("load", track === null ? { scene, mix } : { track, scene, mix });
}

/** The load of the scene editor: the lights show black for the lead-in and at the stop. */
export function editScene(track: string | null, scene: string): Promise<Player> {
  return command("load", track === null ? { scene, blackout: true } : { track, scene, blackout: true });
}

/** Load, then play on the player that took the scene. */
export async function playScene(track: string | null, scene: string): Promise<Player> {
  return play(targetOf(await loadScene(track, scene)));
}

/** The track alone, with no light. `repeat` starts it again at its end. `mix` puts it under the scene that plays. */
export async function playTrack(track: string, repeat = false, mix = false, target?: Target): Promise<Player> {
  return play(targetOf(await command("load", { track, repeat, mix }, target)));
}

const part = encodeURIComponent;

/** The audio file and `music.json` of a track to import, and its scenes. A track with no `music.json` plays alone. */
export interface TrackFiles {
  audio: File;
  music?: File;
  title?: string;
  scenes: File[];
}

export async function importTrack(files: TrackFiles): Promise<string> {
  const form = new FormData();
  form.append("audio", files.audio, files.audio.name);
  if (files.music !== undefined) form.append("music", files.music, files.music.name);
  if (files.title !== undefined) form.append("title", files.title);
  for (const scene of files.scenes) form.append("scene", scene, scene.name);
  const body = await request("/api/library/tracks", { method: "POST", headers: { "X-Studio-Client": CLIENT }, body: form });
  const track = isObject(body) && isObject(body["track"]) ? text(body["track"], "id") : null;
  return need(track);
}

export async function importEffect(file: File): Promise<void> {
  await request("/api/library/effects", {
    method: "POST",
    headers: { "Content-Type": "text/plain; charset=utf-8", "X-Studio-Client": CLIENT },
    body: file,
  });
}

export const effectFile = (module: string): string => `/api/library/effects/${part(module)}`;

/** Each delete moves the files to the trash of the system. */
export async function deleteTrack(track: string): Promise<void> {
  await send(`/api/library/tracks/${part(track)}`, "DELETE", "");
}

export async function deleteEffect(module: string): Promise<void> {
  await send(effectFile(module), "DELETE", "");
}
