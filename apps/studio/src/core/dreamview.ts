// `docs/dreamview.md` gives the fields of `/api/dreamview`.

import { Failure, request, send } from "./http.ts";
import { type Field, fieldsOf, numberOr, oneOf, stringOr, strings } from "./read.ts";

export type Mode = "screen" | "music";
export type State = "off" | "starting" | "on" | "failed";
export type LightState = "ok" | "unreachable" | "no_lan" | "no_color";

export interface Light {
  device: string;
  name: string;
  state: LightState;
  rate: number | null;
  zones: number | null;
  /** The raw text for "More details". */
  error: string | null;
}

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
  id: string | null;
}

export interface Settings {
  version: string;
  mode: Mode;
  lights: string[];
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

export async function dreamview(): Promise<Status> {
  return asStatus(await request("/api/dreamview"));
}

/** The answer can say `failed`, with its `fault`. */
export async function start(mode: Mode): Promise<Status> {
  return asStatus(await send("/api/dreamview/start", "POST", JSON.stringify({ mode })));
}

/** The lights go back to the state that they had at the start. */
export async function stop(): Promise<Status> {
  return asStatus(await send("/api/dreamview/stop", "POST", ""));
}

export async function settings(): Promise<Settings> {
  return asSettings(await request("/api/dreamview/settings"));
}

export async function saveSettings(next: Settings): Promise<Settings> {
  return asSettings(await send("/api/dreamview/settings", "PUT", JSON.stringify(next)));
}
