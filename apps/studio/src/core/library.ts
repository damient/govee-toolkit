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
  /** `performance.now()` when the client read `t`. */
  at: number;
}

type Body = Record<string, unknown>;

const isObject = (value: unknown): value is Body => typeof value === "object" && value !== null && !Array.isArray(value);
const text = (body: Body, key: string): string | null => (typeof body[key] === "string" ? body[key] : null);
const list = (body: Body, key: string): unknown[] | null => (Array.isArray(body[key]) ? body[key] : null);

/** Throws `unreadable` when `value` is `null`. */
function need<T>(value: T | null): T {
  if (value === null) throw new Failure("unreadable");
  return value;
}

/** `GET /api/library`. */
export async function library(): Promise<Library> {
  return readLibrary(await request("/api/library"));
}

const STATES: readonly string[] = ["empty", "stopped", "playing", "paused"] satisfies PlayState[];
const isState = (value: unknown): value is PlayState => typeof value === "string" && STATES.includes(value);

function readFault(value: unknown): Fault {
  if (!isObject(value)) return { light: null, effect: null, error: String(value) };
  return { light: text(value, "light"), effect: text(value, "effect"), error: text(value, "error") ?? "" };
}

/** `null` when `body` is not a state of the player. */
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
    at: performance.now(),
  };
}

/** The time of `player` now, in seconds: it advances while the player plays. */
export function timeOf(player: Player): number {
  return player.state === "playing" ? player.t + (performance.now() - player.at) / 1000 : player.t;
}

/** `GET /api/player`. */
export async function readState(): Promise<Player> {
  const state = readPlayer(await request("/api/player"));
  if (state === null) throw new Failure("unreadable");
  return state;
}

/** A command of the player. The answer is the new state, or a read of it. */
async function command(action: string, body: object = {}): Promise<Player> {
  return readPlayer(await send(`/api/player/${action}`, "POST", JSON.stringify(body))) ?? readState();
}

export const play = (): Promise<Player> => command("play");
export const pause = (): Promise<Player> => command("pause");
export const stop = (): Promise<Player> => command("stop");
/** Stop the scene and keep the track under it. With no track under the scene, the same as `stop`. */
export const lift = (): Promise<Player> => command("lift");
/** `t` is in seconds, from 0 to the duration. Out of range is an error. */
export const seek = (t: number): Promise<Player> => command("seek", { t });

/**
 * `POST /api/player/load`: the player reads the files and opens no stream yet. A `null` track loads a scene with no
 * track. With `mix`, a scene with no track goes over a track that plays alone.
 */
export function loadScene(track: string | null, scene: string, mix = false): Promise<Player> {
  return command("load", track === null ? { scene, mix } : { track, scene, mix });
}

/** `POST /api/player/load`, then `play`. */
export async function playScene(track: string, scene: string): Promise<Player> {
  await command("load", { track, scene });
  return play();
}

/**
 * `POST /api/player/load` with no scene, then `play`: the audio of the track alone, with no light. `repeat` starts it
 * again at its end. With `mix`, the track goes under a scene with no track that the player holds.
 */
export async function playTrack(track: string, repeat = false, mix = false): Promise<Player> {
  await command("load", { track, repeat, mix });
  return play();
}

const part = encodeURIComponent;

/** The audio file and `music.json` of a track to import, and its scenes. A track with no `music.json` plays alone. */
export interface TrackFiles {
  audio: File;
  music?: File;
  title?: string;
  scenes: File[];
}

/** `POST /api/library/tracks`. Answer the ID of the new track. */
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

/** `POST /api/library/effects`. The server checks the manifest. */
export async function importEffect(file: File): Promise<void> {
  await request("/api/library/effects", {
    method: "POST",
    headers: { "Content-Type": "text/plain; charset=utf-8", "X-Studio-Client": CLIENT },
    body: file,
  });
}

/** The address of the `.luau` script of a module, to export it. */
export const effectFile = (module: string): string => `/api/library/effects/${part(module)}`;

/** Each delete moves the files to the trash of the system. */
export async function deleteTrack(track: string): Promise<void> {
  await send(`/api/library/tracks/${part(track)}`, "DELETE", "");
}

export async function deleteEffect(module: string): Promise<void> {
  await send(effectFile(module), "DELETE", "");
}
