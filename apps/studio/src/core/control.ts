import { CLIENT, Failure, request, send } from "./http.ts";
import { devicePath, listOf } from "./api.ts";
import { type MusicChange, type MusicFeatures, musicFeatures, readMusicChange } from "./music.ts";

/** What the mode that answered can take, beside power and brightness. */
export interface Features {
  color: boolean;
  /** The bounds of `Change.kelvin`, or `null` when the mode has no white temperature. */
  colorTemp: [number, number] | null;
  /** The zone count of `Change.segment`, or `null` when the mode paints no zone. */
  segments: number | null;
  /** `Change.gradient` works. */
  gradient: boolean;
  draw: Draw | null;
  /** `GET /api/devices/{id}/scenes` can list scenes that `Change.scene` plays. */
  scene: boolean;
  /** The effects that `Change.music` plays, or `null` without them. */
  music: MusicFeatures | null;
}

export interface Draw {
  cells: number;
  /** `[columns, rows]`, row 0 at the top, or `null` for a strip. */
  grid: [number, number] | null;
}

const isPair = (value: unknown): value is [number, number] =>
  Array.isArray(value) && value.length === 2 && value.every((item) => typeof item === "number");

function draw(value: unknown): Draw | null {
  if (typeof value !== "object" || value === null) return null;
  const cells = "cells" in value && typeof value.cells === "number" && value.cells > 0 ? value.cells : null;
  if (cells === null) return null;
  return { cells, grid: "grid" in value && isPair(value.grid) ? value.grid : null };
}

/** A device that `POST /api/apply` can only switch and dim. */
export const NONE: Features = { color: false, colorTemp: null, segments: null, gradient: false, draw: null, scene: false, music: null };

function features(value: unknown): Features {
  if (typeof value !== "object" || value === null) return NONE;
  const segments = "segments" in value && typeof value.segments === "number" ? value.segments : null;
  return {
    color: "color" in value && value.color === true,
    colorTemp: "color_temp" in value && isPair(value.color_temp) ? value.color_temp : null,
    segments: segments !== null && segments > 0 ? segments : null,
    gradient: "gradient" in value && value.gradient === true,
    draw: "draw" in value ? draw(value.draw) : null,
    scene: "scene" in value && value.scene === true,
    music: "music" in value ? musicFeatures(value.music) : null,
  };
}

/** What a device answered on `GET /api/devices/{id}/status`. A field is `null` when the device does not report it. */
export interface Status {
  on: boolean | null;
  /** A percentage on every unit seen so far. */
  brightness: number | null;
  /** `#RRGGBB`. Black while the device is in white mode. */
  color: string | null;
  /** `0` while the device is in color mode. */
  kelvin: number | null;
  /** The bounds of `Change.brightness`, or `null` when the device has no brightness. */
  range: [number, number] | null;
  features: Features;
  /** The last drawing that the server sent, one `#RRGGBB` per LED. */
  drawing: string[] | null;
  /** The last `Change.scene` that the server sent. A drawing or a solid change sets it back to `null`. */
  scene: string | null;
  /** The `Change.hue` of `scene`: 0 for a scene sent with none, `null` with no `scene`. */
  hue: number | null;
  /** The code of the last `Change.music` that the server sent, as `scene`. */
  music: number | null;
  /** The last `Change.music` that the server sent, with its controls. */
  musicChange: MusicChange | null;
  /** The zones that the server painted since the last solid change. */
  zones: Painted | null;
}

/** One `#RRGGBB` per zone, `null` for a zone that no paint reached, and the gradient of the last paint. */
export interface Painted {
  colors: (string | null)[];
  gradient: boolean;
}

export function readPainted(value: unknown): Painted | null {
  if (typeof value !== "object" || value === null || !("colors" in value) || !Array.isArray(value.colors)) return null;
  const colors = value.colors.map((item: unknown) => (typeof item === "string" ? item : null));
  return { colors, gradient: "gradient" in value && value.gradient === true };
}

const field = <T>(body: object, key: string, check: (value: unknown) => value is T): T | null => {
  const value: unknown = Reflect.get(body, key);
  return check(value) ? value : null;
};
const isBoolean = (value: unknown): value is boolean => typeof value === "boolean";
const isNumber = (value: unknown): value is number => typeof value === "number";
const isString = (value: unknown): value is string => typeof value === "string";
export const isStrings = (value: unknown): value is string[] => Array.isArray(value) && value.every((item) => isString(item));

/** A record of `GET /api/devices/{id}/status`, or of a `status` event. `null` when the device does not answer. */
export function readStatus(body: object): Status | null {
  if (Reflect.get(body, "online") === false) return null;
  return {
    on: field(body, "on", isBoolean),
    brightness: field(body, "brightness", isNumber),
    color: field(body, "color", isString),
    kelvin: field(body, "color_temp_kelvin", isNumber),
    range: field(body, "brightness_range", isPair),
    features: features(Reflect.get(body, "features")),
    drawing: field(body, "drawing", isStrings),
    scene: field(body, "scene", isString),
    hue: field(body, "hue", isNumber),
    music: field(body, "music", isNumber),
    musicChange: readMusicChange(Reflect.get(body, "music_change")),
    zones: readPainted(Reflect.get(body, "zones")),
  };
}

/** The first call can take the scan window. `signal` cancels it: a light that does not answer holds a connection. */
export async function status(id: string, share = false, signal?: AbortSignal): Promise<Status | null> {
  const headers: Record<string, string> = share ? { "X-Studio-Client": CLIENT, "X-Studio-Share": "1" } : {};
  const body = await request(devicePath(id, "status"), signal === undefined ? { headers } : { headers, signal });
  if (typeof body !== "object" || body === null) throw new Failure("unreadable");
  return readStatus(body);
}

export interface Outcome {
  id: string;
  ok: boolean;
  error: string | null;
  /** The light does not answer now. */
  offline?: boolean;
}

export function readOutcome(value: unknown): Outcome {
  if (typeof value !== "object" || value === null || !("id" in value) || typeof value.id !== "string") {
    throw new Failure("unreadable");
  }
  const ok = "ok" in value && value.ok === true;
  const failure = "error" in value && typeof value.error === "object" && value.error !== null ? value.error : null;
  const message =
    failure !== null && "message" in failure && typeof failure.message === "string" ? failure.message : null;
  const offline = failure !== null && "offline" in failure && failure.offline === true;
  return { id: value.id, ok, error: ok ? null : (message ?? "?"), offline };
}

export interface Change {
  power?: boolean;
  /** In `Status.range`. A level out of it is refused. */
  brightness?: number;
  /** `#RRGGBB` over the whole light. */
  color?: string;
  /** A white temperature, in `Features.colorTemp`. */
  kelvin?: number;
  /** Zero-based zones, and the other zones keep their color. Or one color for each zone. */
  segment?: { zones: number[]; color: string } | { colors: string[] };
  /** A `segment` carries it: a paint with no `gradient` sets it off. */
  gradient?: boolean;
  /** The device keeps the drawing after the request. */
  draw?: string[];
  /** The code of a scene of `GET /api/devices/{id}/scenes`, as a string. */
  scene?: string;
  hue?: number;
  /** An effect of `Features.music`, which the light plays from its own microphone. */
  music?: MusicChange;
}

/** When a light fails, the others go ahead. `transition` uses the transition of the settings. */
export async function apply(ids: string[], change: Change, transition = true): Promise<Outcome[]> {
  const { kelvin, ...rest } = change;
  const body = JSON.stringify({ ids, ...rest, color_temp: kelvin, transition });
  return listOf(await send("/api/apply", "POST", body)).map((item) => readOutcome(item));
}

export async function applyOne(id: string, change: Change): Promise<void> {
  const [answer] = await apply([id], change);
  if (answer?.ok !== true) throw new Failure("light", answer?.error ?? "");
}

/** The mean brightness of the lights that are on, or 100 when none is. */
export function meanLevel(states: (Status | null)[]): number {
  const levels = states.flatMap((state) => (state?.on === true && state.brightness !== null ? [state.brightness] : []));
  return levels.length > 0 ? Math.round(levels.reduce((sum, level) => sum + level, 0) / levels.length) : 100;
}

/** What to do with the answer for each item. */
export interface Target<T, C extends Change> {
  id: (item: T) => string;
  took: (item: T, change: C) => void;
  /** The light does not answer now. */
  gone: (item: T) => void;
  failed: (item: T, message: string | null) => void;
}

/**
 * The items that take one change share one request. `changeOf` gives `null` for an item that stays out.
 * `extra` adds to the request of a group. `took` does not get it.
 */
export async function applyEach<T, C extends Change>(
  items: T[],
  changeOf: (item: T) => C | null,
  target: Target<T, C>,
  extra: (members: T[]) => Change = () => ({}),
): Promise<void> {
  const groups = new Map<string, { change: C; members: T[] }>();
  for (const item of items) {
    const change = changeOf(item);
    if (change !== null) {
      const key = JSON.stringify(change);
      const group = groups.get(key) ?? { change, members: [] };
      group.members.push(item);
      groups.set(key, group);
    }
  }
  await Promise.all(
    [...groups.values()].map(async ({ change, members }) => {
      const answers = await apply(members.map((item) => target.id(item)), { ...change, ...extra(members) });
      for (const item of members) {
        const answer = answers.find((one) => one.id === target.id(item));
        if (answer?.ok === true) target.took(item, change);
        else if (answer?.offline === true) target.gone(item);
        else target.failed(item, answer?.error ?? null);
      }
    }),
  );
}
