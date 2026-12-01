// The records of the Stage API, as Studio reads them.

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
  /** The ring of a lamp that holds the pixel: the pixels of one ring circle the axis of the lamp. */
  ring?: number;
}

export interface SceneRef {
  id: string;
  name: string;
  room: string;
}

/** A scene with no track: it plays in silence for `duration` seconds. */
export interface FreeSceneRef extends SceneRef {
  duration: number;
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
  /** `null` is the unset value. */
  optional?: boolean;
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
  /** The scenes with no track. */
  scenes: FreeSceneRef[];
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
  /** Seconds. A scene with no track gives it, a scene of a track does not. */
  duration?: number;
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
  /** `output.lights`: off keeps the preview and sends nothing to the lights. */
  lights: boolean;
}

/** A light of the configuration, with what the layout needs to draw it. */
export interface Fixture {
  id: string;
  name: string | null;
  sku: string | null;
  family: string | null;
  /** The product category of a listed model, for example `LED Bulbs`. `null` for a device file. */
  category: string | null;
  /** `geometry.length_m` of its device file: a strip needs it to draw its chain. */
  length: number | null;
}
