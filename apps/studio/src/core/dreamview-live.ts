// The state of DreamView that every view shares, and the preview stream of `/api/dreamview/preview`.

import { type Mode, type Status, dreamview, start, stop } from "./dreamview.ts";
import { listen } from "./events.ts";

let status: Status | null = null;
const listeners = new Set<(status: Status) => void>();

function set(next: Status): void {
  status = next;
  for (const listener of listeners) listener(next);
}

/** The last state that the server gave, or `null` before the first read. */
export const current = (): Status | null => status;

/** Read the state again. A failure keeps the last state: a server with no DreamView stays at `null`. */
export function refresh(): void {
  dreamview().then(set, () => null);
}

/** Call `listener` at each change of state, until the function that it returns runs. */
export function follow(listener: (status: Status) => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Follow the events of the server. The shell calls it once. */
export function watchDreamview(): void {
  listen((event) => {
    if (event.kind === "dreamview") set(event.status);
    else if (event.kind === "changed" && event.what === "all") refresh();
  });
  refresh();
}

/** Start in `mode`. The events of this tab do not come back: the answer sets the state. */
export async function startDreamview(mode: Mode): Promise<Status> {
  const next = await start(mode);
  set(next);
  return next;
}

export async function stopDreamview(): Promise<Status> {
  const next = await stop();
  set(next);
  return next;
}

/** A frame of the screen, RGB8, row-major. */
export interface Thumbnail {
  width: number;
  height: number;
  rgb: Uint8Array;
}

export interface Frame {
  screen: Thumbnail | null;
  /** 48 bands, from 0 to 1. */
  bands: number[] | null;
  level: number | null;
  beats: number | null;
  /** One `#rrggbb` per zone, by device ID. */
  lights: Record<string, string[]>;
}

export type Watch = "screen" | "audio";

function thumbnail(value: unknown): Thumbnail | null {
  if (typeof value !== "object" || value === null) return null;
  const width: unknown = Reflect.get(value, "width");
  const height: unknown = Reflect.get(value, "height");
  const rgb: unknown = Reflect.get(value, "rgb");
  if (typeof width !== "number" || typeof height !== "number" || typeof rgb !== "string") return null;
  let bytes: Uint8Array;
  try {
    bytes = Uint8Array.from(atob(rgb), (char) => char.codePointAt(0) ?? 0);
  } catch {
    return null;
  }
  return bytes.length < width * height * 3 ? null : { width, height, rgb: bytes };
}

const numbers = (value: unknown): number[] | null =>
  Array.isArray(value) && value.every((item) => typeof item === "number") ? value.map(Number) : null;

function lightsOf(value: unknown): Record<string, string[]> {
  const found: Record<string, string[]> = {};
  if (typeof value !== "object" || value === null) return found;
  for (const [id, colors] of Object.entries(value)) {
    if (Array.isArray(colors)) found[id] = colors.filter((item): item is string => typeof item === "string");
  }
  return found;
}

function frameOf(data: string): Frame | null {
  let body: unknown;
  try {
    body = JSON.parse(data);
  } catch {
    return null;
  }
  if (typeof body !== "object" || body === null) return null;
  const field = (key: string): unknown => Reflect.get(body, key);
  const [level, beats] = [field("level"), field("beats")];
  return {
    screen: thumbnail(field("screen")),
    bands: numbers(field("bands")),
    level: typeof level === "number" ? level : null,
    beats: typeof beats === "number" ? beats : null,
    lights: lightsOf(field("lights")),
  };
}

const RETRY_MS = 1000;

export interface Preview {
  /** Choose what the server captures for the preview. */
  watch(what: Watch[]): void;
}

/** Open the preview until `signal` aborts. A dropped link opens again in silence. */
export function preview(watching: Watch[], listener: (frame: Frame) => void, signal: AbortSignal): Preview {
  let socket: WebSocket | null = null;
  let wanted = watching;
  const tell = (): void => {
    if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ watch: wanted }));
  };
  const open = (): void => {
    if (signal.aborted) return;
    const scheme = location.protocol === "https:" ? "wss:" : "ws:";
    socket = new WebSocket(`${scheme}//${location.host}/api/dreamview/preview`);
    socket.addEventListener("open", tell);
    socket.addEventListener("message", (message: MessageEvent<unknown>) => {
      if (typeof message.data !== "string") return;
      const frame = frameOf(message.data);
      if (frame) listener(frame);
    });
    socket.addEventListener("close", () => {
      if (!signal.aborted) setTimeout(open, RETRY_MS);
    });
  };
  signal.addEventListener("abort", () => {
    socket?.close();
  });
  open();
  return {
    watch: (what) => {
      wanted = what;
      tell();
    },
  };
}
