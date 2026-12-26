import { type Json, isObject, number, objects, text } from "./json.ts";

export interface Player {
  /** `empty`, `stopped`, `playing` or `paused`. */
  state: string;
  track: string | null;
  scene: string | null;
  /** The audio output of the player, or `null` for the default one. */
  device: string | null;
}

export type Bounds = readonly [number, number];

export interface Light {
  id: string;
  on: boolean | null;
  brightness: number | null;
  range: Bounds | null;
  color: boolean;
  /** In kelvin. */
  white: Bounds | null;
}

export interface Scene {
  kind: "basic" | "stage";
  id: string;
  track: string | null;
  name: string;
  title: string | null;
}

export const running = (player: Player): boolean => player.state === "playing" || player.state === "paused";

export function readPlayer(body: Json): Player {
  return {
    state: text(body["state"]) ?? "empty",
    track: text(body["track"]),
    scene: text(body["scene"]),
    device: text(body["device"]),
  };
}

export const ofPlayer = (player: Player): string => (player.device === null ? "" : `?device=${encodeURIComponent(player.device)}`);

function boundsOf(value: unknown): Bounds | null {
  const [min, max] = Array.isArray(value) ? [number(value[0]), number(value[1])] : [null, null];
  return min === null || max === null ? null : [min, max];
}

export function readLight(id: string, status: Json): Light {
  const features = isObject(status["features"]) ? status["features"] : {};
  return {
    id,
    on: typeof status["on"] === "boolean" ? status["on"] : null,
    brightness: number(status["brightness"]),
    range: boundsOf(status["brightness_range"]),
    color: features["color"] === true,
    white: boundsOf(features["color_temp"]),
  };
}

export function readBasicScenes(body: Json): Scene[] {
  return objects(body["scenes"]).flatMap((scene) => {
    const id = text(scene["id"]);
    return id === null ? [] : [{ kind: "basic", id, track: text(scene["track"]), name: text(scene["name"]) ?? id, title: null }];
  });
}

function stageScenes(list: unknown, track: string | null, title: string | null): Scene[] {
  return objects(list).flatMap((scene) => {
    const id = text(scene["id"]);
    return id === null || isObject(scene["error"]) || text(scene["error"]) !== null
      ? []
      : [{ kind: "stage", id, track, name: text(scene["name"]) ?? id, title }];
  });
}

export function readStageScenes(library: Json): Scene[] {
  const tracks = objects(library["tracks"]).flatMap((track) => {
    const id = text(track["id"]);
    return id === null ? [] : stageScenes(track["scenes"], id, text(track["title"]) ?? id);
  });
  return [...stageScenes(library["scenes"], null, null), ...tracks];
}

/** Two tracks can have a scene with the same ID. */
export const keyOf = (scene: Pick<Scene, "kind" | "id" | "track">): string =>
  JSON.stringify(scene.kind === "basic" ? ["basic", scene.id] : ["stage", scene.id, scene.track]);

/** A basic scene with music stops with its track. */
export function shows(scene: Scene, active: string | null, players: readonly Player[]): boolean {
  if (scene.kind === "basic") {
    return active === scene.id && (scene.track === null || players.some((player) => running(player) && player.track === scene.track && player.scene === null));
  }
  return active === null && holder(scene, players) !== undefined;
}

export function holder(scene: Pick<Scene, "id" | "track">, players: readonly Player[]): Player | undefined {
  return players.find((player) => running(player) && player.scene === scene.id && player.track === scene.track);
}

export interface Room {
  id: string;
  name: string;
  devices: string[];
}

export function readRooms(body: Json): Room[] {
  return objects(body["rooms"]).flatMap((room) => {
    const id = text(room["id"]);
    const devices: unknown = room["devices"];
    return id === null ? [] : [{ id, name: text(room["name"]) ?? id, devices: Array.isArray(devices) ? devices.map(String) : [] }];
  });
}

export type Mode = "screen" | "music";

export interface Dreamview {
  /** `off`, `starting`, `on` or `failed`. */
  state: string;
  mode: Mode;
  fault: string | null;
}

export function readDreamview(body: Json): Dreamview {
  const fault = isObject(body["fault"]) ? text(body["fault"]["code"]) : null;
  return { state: text(body["state"]) ?? "off", mode: body["mode"] === "music" ? "music" : "screen", fault };
}

export interface Program {
  id: string;
  name: string;
  running: boolean;
}

/** The IDs of the programs that run, from an answer or an event of Autopilot. */
export function runningIds(body: Json): Set<string | null> {
  const status = isObject(body["status"]) ? body["status"] : {};
  return new Set(objects(status["running"]).map((item) => text(item["program"])));
}

export function readPrograms(body: Json): Program[] {
  const active = runningIds(body);
  return objects(body["programs"]).flatMap((program) => {
    const id = text(program["id"]);
    return id === null ? [] : [{ id, name: text(program["name"]) ?? id, running: active.has(id) }];
  });
}
