import type { Vec3, Block, BlockKind, Placed, Stage, Pixel, SceneRef, FreeSceneRef, Track, Param, Effect, Module, Library, Layer, Cue, Scene, Section, Music, Fixture } from "./stage-types.ts";
import { Failure } from "./http.ts";

export type * from "./stage-types.ts";

type Bag = Record<string, unknown>;

const isBag = (value: unknown): value is Bag => typeof value === "object" && value !== null && !Array.isArray(value);
const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const isString = (value: unknown): value is string => typeof value === "string";
const isVec3 = (value: unknown): value is Vec3 =>
  Array.isArray(value) && value.length === 3 && value.every((item) => isNumber(item));
const numbers = (value: unknown): number[] => (Array.isArray(value) ? value.filter((item) => isNumber(item)) : []);
const list = (value: unknown, key: string): unknown[] => {
  if (Array.isArray(value)) return value;
  const inner = isBag(value) ? value[key] : undefined;
  if (!Array.isArray(inner)) throw new Failure("unreadable");
  return inner;
};

const KINDS: readonly BlockKind[] = ["screen", "shelf", "chair", "sofa", "tree", "camera"];

function block(value: unknown): Block | null {
  if (!isBag(value) || !isString(value.id) || !isVec3(value.position) || !isVec3(value.size)) return null;
  const label = isString(value.label) ? value.label : "";
  const found: Block = { id: value.id, label, color: isString(value.color) ? value.color : "#8b8f98", position: value.position, size: value.size };
  const kind = KINDS.find((k) => k === value.kind);
  if (kind) found.kind = kind;
  if (isVec3(value.facing)) found.facing = value.facing;
  if (isNumber(value.levels) && Number.isInteger(value.levels) && value.levels >= 1 && value.levels <= 20) found.levels = value.levels;
  if (value.leaves === false) found.leaves = false;
  if (value.foliage === "cone" || value.foliage === "cylinder" || value.foliage === "box") found.foliage = value.foliage;
  if (value.leaf === "needle") found.leaf = "needle";
  if (value.shape === "cylinder" || value.shape === "sphere") found.shape = value.shape;
  if (value.shape === "cylinder" && isNumber(value.wall) && value.wall > 0) found.wall = value.wall;
  if (isNumber(value.trunk) && value.trunk >= 0 && value.trunk <= value.size[2]) found.trunk = value.trunk;
  if (isNumber(value.fov) && value.fov >= 10 && value.fov <= 150) found.fov = value.fov;
  if (value.portrait === true) found.portrait = true;
  return found;
}

function isAlong(value: unknown, joints: number): value is number[] {
  if (!Array.isArray(value) || value.length !== joints) return false;
  let last = 0;
  return value.every((v: unknown) => {
    const ok = isNumber(v) && v >= last && v <= 1;
    if (ok) last = v;
    return ok;
  });
}

function placed(value: unknown): Placed | null {
  if (!isBag(value) || !isString(value.device)) return null;
  const light: Placed = { device: value.device };
  if (isVec3(value.position)) light.position = value.position;
  if (isVec3(value.up)) light.up = value.up;
  if (isVec3(value.facing)) light.facing = value.facing;
  if (Array.isArray(value.path) && value.path.every((point) => isVec3(point))) light.path = value.path;
  if (Array.isArray(value.facings) && value.facings.every((front) => isVec3(front))) light.facings = value.facings;
  if (value.free === true && light.path) light.free = true;
  if (light.free && isAlong(value.along, light.path?.length ?? 0)) light.along = value.along;
  return light.position === undefined && light.path === undefined ? null : light;
}

function stageOf(value: unknown): Stage | null {
  if (!isBag(value) || !isString(value.room) || !isVec3(value.size)) return null;
  const objects = Array.isArray(value.objects) ? value.objects.map((item) => block(item)) : [];
  const lights = Array.isArray(value.lights) ? value.lights.map((item) => placed(item)) : [];
  return {
    room: value.room,
    size: value.size,
    ...(value.outdoor === true ? { outdoor: true } : {}),
    ...(value.floor === "gravel" || value.floor === "grass" ? { floor: value.floor } : {}),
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
    const pixel: Pixel = { pos: item.pos, kind: isString(item.kind) ? item.kind : "point", light: isString(item.light) ? item.light : "" };
    if (isNumber(item.ring)) pixel.ring = item.ring;
    out.push(pixel);
  }
  return out;
}

const errorOf = (value: Record<string, unknown>): string | null => (isString(value.error) ? value.error : null);

function param(value: unknown): Param | null {
  if (!isBag(value) || !isString(value.key) || !isString(value.type)) return null;
  const out: Param = { key: value.key, type: value.type, default: value.default };
  if (isNumber(value.min)) out.min = value.min;
  if (isNumber(value.max)) out.max = value.max;
  if (isNumber(value.step)) out.step = value.step;
  if (Array.isArray(value.options)) out.options = value.options.filter((item) => isString(item));
  if (value.optional === true) out.optional = true;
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
  return {
    id: value.id,
    name: isString(manifest.name) ? manifest.name : value.id,
    version: isString(manifest.version) ? manifest.version : "",
    effects,
    error: errorOf(value),
  };
}

function sceneRef(value: unknown): SceneRef | null {
  if (!isBag(value) || !isString(value.id)) return null;
  const room = isString(value.room) ? value.room : "";
  const name = isString(value.name) ? value.name : value.id;
  return {
    id: value.id,
    name,
    room,
    mode: value.mode === "cues" ? "cues" : "stream",
    favorite: value.favorite === true,
    played: isNumber(value.played) ? value.played : null,
    error: errorOf(value),
  };
}

/** A scene that the server cannot read has no duration: it stays in the list, so that the user can delete it. */
function freeScene(value: unknown): FreeSceneRef | null {
  const ref = sceneRef(value);
  if (ref === null || !isBag(value)) return null;
  if (isNumber(value.duration)) return { ...ref, duration: value.duration };
  return ref.error === null ? null : { ...ref, duration: 0 };
}

function trackOf(value: unknown): Track | null {
  if (!isBag(value) || !isString(value.id)) return null;
  const scenes = Array.isArray(value.scenes) ? value.scenes.map((item) => sceneRef(item)).filter((item) => item !== null) : [];
  return {
    id: value.id,
    title: isString(value.title) ? value.title : value.id,
    duration: isNumber(value.duration) ? value.duration : 0,
    scenes,
    error: errorOf(value),
  };
}

export function readLibrary(body: unknown): Library {
  if (!isBag(body)) throw new Failure("unreadable");
  const tracks = Array.isArray(body.tracks) ? body.tracks.map((item) => trackOf(item)).filter((item) => item !== null) : [];
  const scenes = Array.isArray(body.scenes) ? body.scenes.map((item) => freeScene(item)).filter((item) => item !== null) : [];
  const effects = Array.isArray(body.effects) ? body.effects.map((item) => module(item)).filter((item) => item !== null) : [];
  return { tracks, scenes, effects };
}

export function effectOf(library: Library | null, ref: string): Effect | undefined {
  const [from, id] = ref.split("/");
  return library?.effects.find((m) => m.id === from)?.effects.find((e) => e.id === id);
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

/** The music of a scene with no track: no beat, no part, no level. */
export const silence = (duration: number): Music => ({ duration, fps: 1, beats: [], sections: [], bands: [], events: [], rms: [] });

const isCue = (value: unknown): value is Cue =>
  isBag(value) && isString(value.id) && isNumber(value.at) && isBag(value.set) && (value.row === undefined || isString(value.row));

/** A layer or a cue with no `row` takes a row of its own, named after its ID. A scene with no `layers` has none. */
export function readScene(body: unknown): Scene {
  if (!isBag(body)) throw new Failure("unreadable");
  const layers: unknown[] = Array.isArray(body.layers) ? body.layers : [];
  if (!layers.every((item) => isLayer(item))) throw new Failure("unreadable");
  for (const layer of layers) if (!isString(layer.row)) layer.row = layer.id;
  const scene: Scene = { ...body, name: isString(body.name) ? body.name : "", room: isString(body.room) ? body.room : "", layers };
  if (body.mode !== "cues") return scene;
  const cues: unknown[] = Array.isArray(body.cues) ? body.cues : [];
  if (!cues.every((item) => isCue(item))) throw new Failure("unreadable");
  for (const cue of cues) if (!isString(cue.row)) cue.row = cue.id;
  return { ...scene, mode: "cues", cues };
}

/** The scene as the server takes it: a `cues` scene gives no `layers`, a `stream` scene no `cues`. */
export function wireScene(scene: Scene): Record<string, unknown> {
  const { layers, cues, ...rest } = scene;
  return scene.mode === "cues" ? { ...rest, cues: cues ?? [] } : { ...rest, layers };
}

export function readFixtures(body: unknown): Fixture[] {
  return list(body, "devices").flatMap((item) => {
    if (!isBag(item) || !isString(item.id)) return [];
    const text = (key: string): string | null => {
      const value = item[key];
      return isString(value) ? value : null;
    };
    const length = isNumber(item.length_m) && item.length_m > 0 ? item.length_m : null;
    const units = isNumber(item.units) && item.units >= 2 ? Math.round(item.units) : null;
    const spacing = isNumber(item.spacing_m) && item.spacing_m > 0 ? item.spacing_m : null;
    const chain = units !== null && spacing !== null ? { units, spacing } : null;
    return [{ id: item.id, name: text("name"), sku: text("sku"), family: text("family"), category: text("category"), length, chain }];
  });
}
