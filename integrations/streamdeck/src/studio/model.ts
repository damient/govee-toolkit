import { type Json, isObject, number, objects, text } from "./json.ts";

export interface Player {
  /** `empty`, `stopped`, `playing` or `paused`. */
  state: string;
  track: string | null;
  scene: string | null;
  /** The audio output of the player, or `null` for the default one. */
  device: string | null;
}

export interface Light {
  id: string;
  /** `null` when the light did not answer. */
  on: boolean | null;
  brightness: number | null;
  range: readonly [number, number] | null;
}

export interface Scene {
  kind: "basic" | "stage";
  id: string;
  track: string | null;
  name: string;
  /** The title of the track of a Stage scene. */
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

/** The query that names the player of this state. */
export const ofPlayer = (player: Player): string => (player.device === null ? "" : `?device=${encodeURIComponent(player.device)}`);

export function readLight(id: string, status: Json): Light {
  const range = status["brightness_range"];
  const [min, max] = Array.isArray(range) ? [number(range[0]), number(range[1])] : [null, null];
  return {
    id,
    on: typeof status["on"] === "boolean" ? status["on"] : null,
    brightness: number(status["brightness"]),
    range: min === null || max === null ? null : [min, max],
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
    // An item with an error does not load.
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

/** The value of a scene in the settings of a key. Two tracks can have a scene with the same ID. */
export const keyOf = (scene: Pick<Scene, "kind" | "id" | "track">): string =>
  JSON.stringify(scene.kind === "basic" ? ["basic", scene.id] : ["stage", scene.id, scene.track]);

/** Whether the lights show the scene now. A basic scene with music stops with its track. */
export function shows(scene: Scene, active: string | null, players: readonly Player[]): boolean {
  if (scene.kind === "basic") {
    return active === scene.id && (scene.track === null || players.some((player) => running(player) && player.track === scene.track && player.scene === null));
  }
  return active === null && holder(scene, players) !== undefined;
}

/** The player that plays or pauses a Stage scene. */
export function holder(scene: Pick<Scene, "id" | "track">, players: readonly Player[]): Player | undefined {
  return players.find((player) => running(player) && player.scene === scene.id && player.track === scene.track);
}
