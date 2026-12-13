// The state of DreamView that every view shares, and the preview stream of `/api/dreamview/preview`.

import { type Mode, type Status, dreamview, start, stop } from "./dreamview.ts";
import { listen } from "./events.ts";
import { stopShare } from "./screen-share.ts";

let status: Status | null = null;
const listeners = new Set<(status: Status) => void>();

function set(next: Status): void {
  status = next;
  // The share of this browser lives as long as the run.
  if (next.state === "off" || next.state === "failed") stopShare();
  for (const listener of listeners) listener(next);
}

/** The last state that the server gave, or `null` before the first read. */
export const current = (): Status | null => status;

/** `true` while DreamView starts or runs. */
export const running = (next: Status | null): boolean => next?.state === "on" || next?.state === "starting";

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
  let text: string;
  try {
    text = atob(rgb);
  } catch {
    return null;
  }
  // A plain loop: `Uint8Array.from` with a map callback is slow at 10 frames a second.
  const bytes = new Uint8Array(text.length);
  for (let index = 0; index < text.length; index += 1) bytes[index] = text.codePointAt(index) ?? 0;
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

/** A message without `screen` keeps `last`: the server leaves out a screen that did not change. */
function frameOf(data: string, last: Thumbnail | null): Frame | null {
  let body: unknown;
  try {
    body = JSON.parse(data);
  } catch {
    return null;
  }
  if (typeof body !== "object" || body === null) return null;
  const field = (key: string): unknown => Reflect.get(body, key);
  const [level, beats, screen] = [field("level"), field("beats"), field("screen")];
  return {
    screen: screen === undefined ? last : thumbnail(screen),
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
  let screen: Thumbnail | null = null;
  const tell = (): void => {
    if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ watch: wanted }));
  };
  const open = (): void => {
    if (signal.aborted) return;
    const scheme = location.protocol === "https:" ? "wss:" : "ws:";
    socket = new WebSocket(`${scheme}//${location.host}/api/dreamview/preview`);
    screen = null;
    socket.addEventListener("open", tell);
    socket.addEventListener("message", (message: MessageEvent<unknown>) => {
      if (typeof message.data !== "string") return;
      const frame = frameOf(message.data, screen);
      if (!frame) return;
      screen = frame.screen;
      listener(frame);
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
