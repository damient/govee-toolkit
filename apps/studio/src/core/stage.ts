import { Failure, request, send } from "./http.ts";
import {
  type Library,
  type Music,
  type Pixel,
  type PlayerState,
  type Scene,
  type Stage,
  type Fixture,
  readFixtures,
  readLibrary,
  readMusic,
  readPixels,
  readPlayer,
  readScene,
  readStages,
} from "./stage-read.ts";

export type * from "./stage-read.ts";

const enc = encodeURIComponent;
const track = (id: string): string => `/api/library/tracks/${enc(id)}`;

/** `GET /api/devices`, with the length of each strip. */
export async function fixtures(): Promise<Fixture[]> {
  return readFixtures(await request("/api/devices"));
}

/** `GET /api/stages`: the layouts of `stages.json`. */
export async function stages(): Promise<Stage[]> {
  return readStages(await request("/api/stages"));
}

/** `PUT /api/stages/{room}`. */
export async function saveStage(stage: Stage): Promise<void> {
  await send(`/api/stages/${enc(stage.room)}`, "PUT", JSON.stringify(stage));
}

/** `GET /api/stages/{room}/pixels`, in the order of the preview frames. */
export async function pixels(room: string): Promise<Pixel[]> {
  return readPixels(await request(`/api/stages/${enc(room)}/pixels`));
}

/** `GET /api/library`. */
export async function library(): Promise<Library> {
  return readLibrary(await request("/api/library"));
}

/** `GET /api/library/tracks/{track}/music`. */
export async function music(trackId: string): Promise<Music> {
  return readMusic(await request(`${track(trackId)}/music`));
}

export const audioUrl = (trackId: string): string => `${track(trackId)}/audio`;

/** `GET /api/library/tracks/{track}/scenes/{scene}`. */
export async function scene(trackId: string, id: string): Promise<Scene> {
  return readScene(await request(`${track(trackId)}/scenes/${enc(id)}`));
}

/** `PUT /api/library/tracks/{track}/scenes/{scene}`. The server checks the scene before the write. */
export async function saveScene(trackId: string, id: string, data: Scene): Promise<void> {
  await send(`${track(trackId)}/scenes/${enc(id)}`, "PUT", JSON.stringify(data));
}

/** `POST /api/library/tracks/{track}/scenes`: a new scene for `room`, or a copy of `from`. Answers the new ID. */
export async function createScene(trackId: string, body: { name: string; room: string } | { from: string }): Promise<string> {
  const answer = await send(`${track(trackId)}/scenes`, "POST", JSON.stringify(body));
  if (typeof answer !== "object" || answer === null || !("id" in answer) || typeof answer.id !== "string") {
    throw new Failure("unreadable");
  }
  return answer.id;
}

/** `DELETE /api/library/tracks/{track}/scenes/{scene}`: the server moves the file to the trash. */
export async function deleteScene(trackId: string, id: string): Promise<void> {
  await send(`${track(trackId)}/scenes/${enc(id)}`, "DELETE", "");
}

/** `GET /api/player`. */
export async function player(): Promise<PlayerState> {
  const state = readPlayer(await request("/api/player"));
  if (state === null) throw new Failure("unreadable");
  return state;
}

/** `POST /api/player/load`: the player reads the files and opens no stream yet. Each command answers the state, or `null` when the answer has another shape. */
export async function load(trackId: string, sceneId: string): Promise<PlayerState | null> {
  return readPlayer(await send("/api/player/load", "POST", JSON.stringify({ track: trackId, scene: sceneId })));
}

/** `POST /api/player/{play|pause|stop}`. */
export async function transport(action: "play" | "pause" | "stop"): Promise<PlayerState | null> {
  return readPlayer(await send(`/api/player/${action}`, "POST", ""));
}

/** `POST /api/player/seek`. `t` is in seconds. */
export async function seek(t: number): Promise<PlayerState | null> {
  return readPlayer(await send("/api/player/seek", "POST", JSON.stringify({ t })));
}

/** `PUT /api/player/scene`: the player renders `data` from now, and writes no file. The scene must target the loaded room. */
export async function liveScene(data: Scene): Promise<void> {
  await send("/api/player/scene", "PUT", JSON.stringify(data));
}

/** `PUT /api/player/output`: `lights` off keeps the preview and sends nothing to the lights. */
export async function output(lights: boolean, audio: boolean): Promise<void> {
  await send("/api/player/output", "PUT", JSON.stringify({ lights, audio }));
}

/** One preview frame: `rgb` holds 3 bytes per pixel, in the order of `pixels()`. */
export interface Frame {
  t: number;
  rgb: Uint8Array;
}

const MAGIC = "GSF1";
const HEAD = 16;

/** Decode a binary message of `/api/player/ws`. `null` when it is not a `GSF1` frame. */
export function decodeFrame(buffer: ArrayBuffer): Frame | null {
  if (buffer.byteLength < HEAD) return null;
  const data = new DataView(buffer);
  const magic = String.fromCodePoint(...new Uint8Array(buffer, 0, 4));
  if (magic !== MAGIC) return null;
  const count = data.getUint32(12, true);
  if (buffer.byteLength < HEAD + count * 3) return null;
  return { t: data.getFloat64(4, true), rgb: new Uint8Array(buffer, HEAD, count * 3) };
}

export interface Preview {
  frame: (frame: Frame) => void;
  state: (state: PlayerState) => void;
}

const RETRY_MS = 1000;

/** Open `/api/player/ws` until `signal` aborts. A dropped link opens again in silence. */
export function preview(listener: Preview, signal: AbortSignal): void {
  let socket: WebSocket | null = null;
  const open = (): void => {
    if (signal.aborted) return;
    const scheme = location.protocol === "https:" ? "wss:" : "ws:";
    socket = new WebSocket(`${scheme}//${location.host}/api/player/ws`);
    socket.binaryType = "arraybuffer";
    socket.addEventListener("message", (message: MessageEvent<unknown>) => {
      if (message.data instanceof ArrayBuffer) {
        const frame = decodeFrame(message.data);
        if (frame) listener.frame(frame);
      } else if (typeof message.data === "string") {
        let body: unknown = null;
        try {
          body = JSON.parse(message.data);
        } catch {
          return;
        }
        const state = readPlayer(body);
        if (state) listener.state(state);
      }
    });
    socket.addEventListener("close", () => {
      if (!signal.aborted) setTimeout(open, RETRY_MS);
    });
  };
  signal.addEventListener("abort", () => {
    socket?.close();
  });
  open();
}
