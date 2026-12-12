// `/api/dreamview`: the colors of the screen or of the sound, sent to the lights over `lan`.

import { Failure, request, send } from "./http.ts";

export type Mode = "screen" | "music";
export type State = "off" | "starting" | "on" | "failed";
export type LightState = "ok" | "unreachable" | "no_lan" | "no_color";

export interface Light {
  device: string;
  name: string;
  state: LightState;
  /** The frames per second that reach the light, or `null` while it gets none. */
  rate: number | null;
  /** The zone count of the stream, or of the device file before a start. */
  zones: number | null;
  /** Why the light did not open: the raw text for "More details". */
  error: string | null;
}

/** `code` is `permission`, `unsupported` or another code of the server. */
export interface Fault {
  code: string;
  message: string;
}

export interface Status {
  state: State;
  mode: Mode;
  lights: Light[];
  fault: Fault | null;
}

/** One cell of the grid. `from` and `to` are zero-based zones, both included. */
export interface Cell {
  col: number;
  row: number;
  device: string;
  from: number;
  to: number;
}

export const EFFECTS = [
  "pulse",
  "level",
  "flash",
  "keys",
  "sweep",
  "bloom",
  "glide",
  "mosaic",
  "orbit",
  "sparks",
  "ripple",
  "bounce",
  "chase",
  "ping_pong",
  "rotate",
] as const;
export type Effect = (typeof EFFECTS)[number];

export interface Source {
  kind: "output" | "input";
  /** `null`: the default device of the kind. */
  id: string | null;
}

export interface Settings {
  version: string;
  mode: Mode;
  /** Empty: every light with a `lan` segment channel. */
  lights: string[];
  /** The room whose lights DreamView takes, and the room of the `room` mapping. `null`: every room. */
  room: string | null;
  brightness: number;
  light_brightness: Record<string, number>;
  screen: {
    display: string | null;
    mapping: "grid" | "room";
    grid: { cols: number; rows: number; cells: Cell[] };
    saturation: number;
    smoothing: number;
    black_borders: boolean;
  };
  music: {
    source: Source;
    effect: Effect;
    sensitivity: number;
    palette: string[];
    speed: number;
    /** `lights`: each light runs the effect. `room`: the effect runs once along `direction` over the 3D room. */
    mapping: "lights" | "room";
    direction: Direction;
  };
}

export const DIRECTIONS = ["auto", "width", "depth", "height", "radius", "around", "random"] as const;
export type Direction = (typeof DIRECTIONS)[number];

/** The bounds that the server checks. */
export const LIMITS = {
  cols: [1, 96],
  rows: [1, 54],
  saturation: [1, 2],
  smoothing: [0, 0.95],
  palette: [1, 8],
} as const;

type Field = (key: string) => unknown;

export const fieldsOf = (value: unknown): Field | null =>
  typeof value === "object" && value !== null ? (key: string): unknown => Reflect.get(value, key) : null;

export function oneOf<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return allowed.find((item) => item === value) ?? fallback;
}

export const numberOr = (value: unknown, fallback: number): number =>
  typeof value === "number" && Number.isFinite(value) ? value : fallback;
export const stringOr = (value: unknown, fallback: string | null): string | null =>
  typeof value === "string" ? value : fallback;
const strings = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((item): item is string => typeof item === "string") : [];

function readLight(value: unknown): Light | null {
  const field = fieldsOf(value);
  if (field === null || typeof field("device") !== "string") return null;
  const device = String(field("device"));
  const rate = field("rate_hz");
  const zones = field("zones");
  return {
    device,
    name: stringOr(field("name"), null) ?? device,
    state: oneOf(field("state"), ["ok", "unreachable", "no_lan", "no_color"], "unreachable"),
    rate: typeof rate === "number" ? rate : null,
    zones: typeof zones === "number" && zones > 0 ? zones : null,
    error: stringOr(field("error"), null),
  };
}

function readFault(value: unknown): Fault | null {
  const field = fieldsOf(value);
  if (field === null) return null;
  return { code: stringOr(field("code"), "") ?? "", message: stringOr(field("message"), "") ?? "" };
}

/** `null` when `body` is not a status. */
export function readStatus(body: unknown): Status | null {
  const field = fieldsOf(body);
  if (field === null || typeof field("state") !== "string") return null;
  const raw = field("lights");
  const lights: unknown[] = Array.isArray(raw) ? raw : [];
  return {
    state: oneOf(field("state"), ["off", "starting", "on", "failed"], "off"),
    mode: oneOf(field("mode"), ["screen", "music"], "screen"),
    lights: lights.flatMap((item) => readLight(item) ?? []),
    fault: readFault(field("fault")),
  };
}

function asStatus(body: unknown): Status {
  const status = readStatus(body);
  if (status === null) throw new Failure("unreadable");
  return status;
}

function readCell(value: unknown): Cell | null {
  const field = fieldsOf(value);
  if (field === null || typeof field("device") !== "string") return null;
  const [col, row, from, to] = ["col", "row", "from", "to"].map((key) => numberOr(field(key), 0));
  return { col: col ?? 0, row: row ?? 0, device: String(field("device")), from: from ?? 0, to: to ?? 0 };
}

function readScreen(field: Field): Settings["screen"] {
  const grid = fieldsOf(field("grid"));
  const raw = grid?.("cells");
  const cells: unknown[] = Array.isArray(raw) ? raw : [];
  return {
    display: stringOr(field("display"), null),
    mapping: oneOf(field("mapping"), ["grid", "room"], "grid"),
    grid: {
      cols: numberOr(grid?.("cols"), 16),
      rows: numberOr(grid?.("rows"), 9),
      cells: cells.flatMap((item) => readCell(item) ?? []),
    },
    saturation: numberOr(field("saturation"), 1.3),
    smoothing: numberOr(field("smoothing"), 0.4),
    black_borders: field("black_borders") !== false,
  };
}

function readMusic(field: Field): Settings["music"] {
  const source = fieldsOf(field("source"));
  const palette = strings(field("palette"));
  return {
    source: { kind: oneOf(source?.("kind"), ["output", "input"], "output"), id: stringOr(source?.("id"), null) },
    effect: oneOf(field("effect"), EFFECTS, "pulse"),
    sensitivity: numberOr(field("sensitivity"), 50),
    palette: palette.length > 0 ? palette : ["#ff0044", "#00ccff"],
    speed: numberOr(field("speed"), 50),
    mapping: oneOf(field("mapping"), ["lights", "room"], "lights"),
    direction: oneOf(field("direction"), DIRECTIONS, "auto"),
  };
}

function asSettings(body: unknown): Settings {
  const field = fieldsOf(body);
  const screen = fieldsOf(field?.("screen"));
  const music = fieldsOf(field?.("music"));
  if (field === null || screen === null || music === null) throw new Failure("unreadable");
  const levels = fieldsOf(field("light_brightness"));
  const lightBrightness: Record<string, number> = {};
  const raw = field("light_brightness");
  if (levels !== null && typeof raw === "object" && raw !== null) {
    for (const key of Object.keys(raw)) {
      const level = levels(key);
      if (typeof level === "number") lightBrightness[key] = level;
    }
  }
  return {
    version: stringOr(field("version"), "0.1.0") ?? "0.1.0",
    mode: oneOf(field("mode"), ["screen", "music"], "screen"),
    lights: strings(field("lights")),
    room: stringOr(field("room"), null),
    brightness: numberOr(field("brightness"), 100),
    light_brightness: lightBrightness,
    screen: readScreen(screen),
    music: readMusic(music),
  };
}

/** `GET /api/dreamview`. */
export async function dreamview(): Promise<Status> {
  return asStatus(await request("/api/dreamview"));
}

/** `POST /api/dreamview/start`. The answer can say `failed`, with its `fault`. */
export async function start(mode: Mode): Promise<Status> {
  return asStatus(await send("/api/dreamview/start", "POST", JSON.stringify({ mode })));
}

/** `POST /api/dreamview/stop`: the lights go back to the state that they had at the start. */
export async function stop(): Promise<Status> {
  return asStatus(await send("/api/dreamview/stop", "POST", ""));
}

/** `GET /api/dreamview/settings`. */
export async function settings(): Promise<Settings> {
  return asSettings(await request("/api/dreamview/settings"));
}

/** `PUT /api/dreamview/settings`. A bad value fails as `refused`, and its message names the field. */
export async function saveSettings(next: Settings): Promise<Settings> {
  return asSettings(await send("/api/dreamview/settings", "PUT", JSON.stringify(next)));
}
