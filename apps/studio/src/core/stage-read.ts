import { Failure } from "./http.ts";

/** Metres. `x` along the width, `y` along the depth, `z` up. */
export type Vec3 = [number, number, number];

export interface Block {
  id: string;
  label: string;
  color: string;
  /** The corner nearest to the origin. */
  position: Vec3;
  size: Vec3;
}

/** A lamp carries `up` and `facing`. A strip carries `path`, 25 cm between joints, joint 0 is segment 1. */
export interface Placed {
  device: string;
  position?: Vec3;
  up?: Vec3;
  facing?: Vec3;
  path?: Vec3[];
}

export interface Stage {
  room: string;
  size: Vec3;
  objects: Block[];
  lights: Placed[];
}

export interface Pixel {
  pos: Vec3;
  kind: string;
  /** The device ID. */
  light: string;
}

export interface SceneRef {
  id: string;
  name: string;
  room: string;
}

export interface Track {
  id: string;
  title: string;
  /** Seconds. */
  duration: number;
  scenes: SceneRef[];
}

export interface Param {
  key: string;
  type: string;
  default: unknown;
  min?: number;
  max?: number;
  step?: number;
  options?: string[];
}

export interface Effect {
  id: string;
  name: string;
  params: Param[];
}

export interface Module {
  id: string;
  name: string;
  effects: Effect[];
}

export interface Library {
  tracks: Track[];
  effects: Module[];
}

/** A layer of a scene. The keys that Studio does not edit stay as they are. */
export interface Layer {
  [key: string]: unknown;
  id: string;
  row: string;
  effect: string;
  from?: number;
  to?: number;
  fade?: number | [number, number];
  opacity?: number;
  blend?: string;
  sharp?: boolean;
  params?: Record<string, unknown>;
}

export interface Row {
  id: string;
  label: string;
}

export interface Scene {
  [key: string]: unknown;
  name: string;
  room: string;
  rows?: Row[];
  layers: Layer[];
}

export interface Section {
  start: number;
  end: number;
  label: string;
}

export interface Music {
  duration: number;
  fps: number;
  beats: number[];
  sections: Section[];
  /** The band names of `series`. */
  bands: string[];
  /** The event kinds of `events`. */
  events: string[];
  /** 0 to 255, one value per frame. */
  rms: number[];
}

export interface PlayerState {
  state: string;
  t: number;
  track: string | null;
  scene: string | null;
  faults: unknown[];
}

/** A light of the configuration, with what the layout needs to draw it. */
export interface Fixture {
  id: string;
  name: string | null;
  sku: string | null;
  family: string | null;
  /** `geometry.length_m` of its device file: a strip needs it to draw its chain. */
  length: number | null;
}

type Bag = Record<string, unknown>;

const isBag = (value: unknown): value is Bag => typeof value === "object" && value !== null && !Array.isArray(value);
const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const isString = (value: unknown): value is string => typeof value === "string";
export const isVec3 = (value: unknown): value is Vec3 =>
  Array.isArray(value) && value.length === 3 && value.every((item) => isNumber(item));
const numbers = (value: unknown): number[] => (Array.isArray(value) ? value.filter((item) => isNumber(item)) : []);
const list = (value: unknown, key: string): unknown[] => {
  if (Array.isArray(value)) return value;
  const inner = isBag(value) ? value[key] : undefined;
  if (!Array.isArray(inner)) throw new Failure("unreadable");
  return inner;
};

function block(value: unknown): Block | null {
  if (!isBag(value) || !isString(value.id) || !isVec3(value.position) || !isVec3(value.size)) return null;
  const label = isString(value.label) ? value.label : "";
  return { id: value.id, label, color: isString(value.color) ? value.color : "#8b8f98", position: value.position, size: value.size };
}

function placed(value: unknown): Placed | null {
  if (!isBag(value) || !isString(value.device)) return null;
  const light: Placed = { device: value.device };
  if (isVec3(value.position)) light.position = value.position;
  if (isVec3(value.up)) light.up = value.up;
  if (isVec3(value.facing)) light.facing = value.facing;
  if (Array.isArray(value.path) && value.path.every((point) => isVec3(point))) light.path = value.path;
  return light.position === undefined && light.path === undefined ? null : light;
}

function stageOf(value: unknown): Stage | null {
  if (!isBag(value) || !isString(value.room) || !isVec3(value.size)) return null;
  const objects = Array.isArray(value.objects) ? value.objects.map((item) => block(item)) : [];
  const lights = Array.isArray(value.lights) ? value.lights.map((item) => placed(item)) : [];
  return {
    room: value.room,
    size: value.size,
    objects: objects.filter((item) => item !== null),
    lights: lights.filter((item) => item !== null),
  };
}

export function readStages(body: unknown): Stage[] {
  return list(body, "stages")
    .map((item) => stageOf(item))
    .filter((item) => item !== null);
}

export function readPixels(body: unknown): Pixel[] {
  const items = list(body, "pixels");
  const out: Pixel[] = [];
  for (const item of items) {
    if (!isBag(item) || !isVec3(item.pos)) throw new Failure("unreadable");
    out.push({ pos: item.pos, kind: isString(item.kind) ? item.kind : "point", light: isString(item.light) ? item.light : "" });
  }
  return out;
}

function param(value: unknown): Param | null {
  if (!isBag(value) || !isString(value.key) || !isString(value.type)) return null;
  const out: Param = { key: value.key, type: value.type, default: value.default };
  if (isNumber(value.min)) out.min = value.min;
  if (isNumber(value.max)) out.max = value.max;
  if (isNumber(value.step)) out.step = value.step;
  if (Array.isArray(value.options)) out.options = value.options.filter((item) => isString(item));
  return out;
}

function effect(value: unknown): Effect | null {
  if (!isBag(value) || !isString(value.id)) return null;
  const params = Array.isArray(value.params) ? value.params.map((item) => param(item)).filter((item) => item !== null) : [];
  return { id: value.id, name: isString(value.name) ? value.name : value.id, params };
}

function module(value: unknown): Module | null {
  if (!isBag(value) || !isString(value.id)) return null;
  const manifest = isBag(value.manifest) ? value.manifest : value;
  const effects = Array.isArray(manifest.effects) ? manifest.effects.map((item) => effect(item)).filter((item) => item !== null) : [];
  return { id: value.id, name: isString(manifest.name) ? manifest.name : value.id, effects };
}

function sceneRef(value: unknown): SceneRef | null {
  if (!isBag(value) || !isString(value.id)) return null;
  return { id: value.id, name: isString(value.name) ? value.name : value.id, room: isString(value.room) ? value.room : "" };
}

function trackOf(value: unknown): Track | null {
  if (!isBag(value) || !isString(value.id)) return null;
  const scenes = Array.isArray(value.scenes) ? value.scenes.map((item) => sceneRef(item)).filter((item) => item !== null) : [];
  return {
    id: value.id,
    title: isString(value.title) ? value.title : value.id,
    duration: isNumber(value.duration) ? value.duration : 0,
    scenes,
  };
}

export function readLibrary(body: unknown): Library {
  if (!isBag(body)) throw new Failure("unreadable");
  const tracks = Array.isArray(body.tracks) ? body.tracks.map((item) => trackOf(item)).filter((item) => item !== null) : [];
  const effects = Array.isArray(body.effects) ? body.effects.map((item) => module(item)).filter((item) => item !== null) : [];
  return { tracks, effects };
}

export function readMusic(body: unknown): Music {
  if (!isBag(body) || !isNumber(body.duration)) throw new Failure("unreadable");
  const series = isBag(body.series) ? body.series : {};
  const sections = Array.isArray(body.sections) ? body.sections : [];
  return {
    duration: body.duration,
    fps: isNumber(body.fps) && body.fps > 0 ? body.fps : 1,
    beats: numbers(body.beats),
    sections: sections.filter(
      (item): item is Section => isBag(item) && isNumber(item.start) && isNumber(item.end) && isString(item.label),
    ),
    bands: Object.keys(series).filter((key) => key !== "spectrum"),
    events: isBag(body.events) ? Object.keys(body.events) : [],
    rms: numbers(series.rms),
  };
}

const isLayer = (value: unknown): value is Layer =>
  isBag(value) && isString(value.id) && isString(value.effect) && (value.row === undefined || isString(value.row));

/** A layer with no `row` takes a row of its own, named after its ID. */
export function readScene(body: unknown): Scene {
  if (!isBag(body) || !Array.isArray(body.layers)) throw new Failure("unreadable");
  const layers: unknown[] = body.layers;
  if (!layers.every((item) => isLayer(item))) throw new Failure("unreadable");
  for (const layer of layers) if (!isString(layer.row)) layer.row = layer.id;
  return { ...body, name: isString(body.name) ? body.name : "", room: isString(body.room) ? body.room : "", layers };
}

export function readPlayer(value: unknown): PlayerState | null {
  if (!isBag(value) || !isString(value.state)) return null;
  return {
    state: value.state,
    t: isNumber(value.t) ? value.t : 0,
    track: isString(value.track) ? value.track : null,
    scene: isString(value.scene) ? value.scene : null,
    faults: Array.isArray(value.faults) ? value.faults : [],
  };
}

export function readFixtures(body: unknown): Fixture[] {
  return list(body, "devices").flatMap((item) => {
    if (!isBag(item) || !isString(item.id)) return [];
    const text = (key: string): string | null => {
      const value = item[key];
      return isString(value) ? value : null;
    };
    const length = isNumber(item.length_m) && item.length_m > 0 ? item.length_m : null;
    return [{ id: item.id, name: text("name"), sku: text("sku"), family: text("family"), length }];
  });
}
